//! Turning Hedon on and off, scanning for toys, and OSCQuery's status.

use super::*;

/// Turning on and off one at a time: turning off lets go of the state lock
/// while it waits for Buttplug, so this keeps a turn on from starting in
/// that gap.
static ON_OFF: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[allow(
    clippy::await_holding_lock,
    reason = "the awaits under the lock are on Hedon's own tasks and channel, which answer at once; Buttplug is awaited with the lock let go"
)]
pub async fn native_hedon_disable(
    vc_state: tauri::State<'_, VCStateMutex>,
) -> Result<(), VCFeError> {
    let _one_at_a_time = ON_OFF.lock().await;
    let mut vc_lock = vc_state.0.lock();
    trace!("Got vc_lock");
    if let RunningState::Stopped = vc_lock.running {
        return Err(VCFeError::DisableFailure);
    }

    trace!("Calling destroy_toy_update_handler()");
    vc_lock.destroy_toy_update_handler().await;
    trace!("TUH destroyed");

    // Without a toy service (none chosen, or it dropped while on) there are
    // no toys to stop, and turning off still has to work. Waits for
    // Buttplug without holding the state lock, so a slow Bluetooth stack
    // can't hold up panic, OSC or the window
    let stops = vc_lock
        .bp_client
        .as_ref()
        .map(|bpc| (bpc.stop_scanning(), bpc.stop_all_devices()));
    if let Some((stop_scanning, stop_all)) = stops {
        drop(vc_lock);
        let _ = stop_scanning.await;
        if let Err(e) = stop_all.await {
            warn!("Couldn't stop every toy while turning off: {}", e);
        }
        info!("ButtplugClient stopped operations");
        vc_lock = vc_state.0.lock();
    }
    scan::scan_stopped();

    // Only fails if the toy runtime task has stopped, in which case nothing
    // is running to reset
    if vc_lock
        .tme_send_tx
        .send(ToyManagementEvent::Sig(TmSig::TMHReset))
        .is_err()
    {
        logerr!("Couldn't send TMHReset: the toy runtime task has stopped");
    } else {
        info!("Sent TMHReset signal");
    }

    vc_lock.running = RunningState::Stopped;

    info!("Starting disabled state OSC cmd listener");
    match vc_lock.start_disabled_listener() {
        Ok(()) => (),
        Err(_e) => {
            return Err(VCFeError::Vcore(
                VcoreError::DisabledOscListenerThreadRunning,
            ))
        }
    }

    Ok(())
}

#[allow(
    clippy::await_holding_lock,
    reason = "the awaits under the lock are on Hedon's own tasks and channel, which answer at once; Buttplug is awaited with the lock let go"
)]
pub async fn native_hedon_enable(
    vc_state: tauri::State<'_, VCStateMutex>,
) -> Result<(), VCFeError> {
    let _one_at_a_time = ON_OFF.lock().await;
    let mut vc_lock = vc_state.0.lock();

    if let RunningState::Running = vc_lock.running {
        return Ok(());
    }

    // No toy service needed: Hedon also runs for what isn't a toy, and toys
    // join whenever the toy service connects
    info!("Stopping DOL");
    vc_lock.stop_disabled_listener().await;

    let result = start_session(&mut vc_lock).await;
    if result.is_err() {
        // Still off: listen for the avatar turning Hedon on, and keep
        // the port held
        info!("Couldn't turn on: starting the DOL again");
        vc_lock.restart_disabled_listener();
    }
    result
}

/// Starts listening for OSC, which turns Hedon on.
async fn start_session(vc_lock: &mut HedonState) -> Result<(), VCFeError> {
    if vc_lock
        .tme_send_tx
        .send(ToyManagementEvent::Sig(TmSig::StartListening(
            vc_lock.config.networking.clone(),
        )))
        .is_err()
    {
        logerr!("Couldn't send StartListening: the toy runtime task has stopped");
        return Err(VCFeError::EnableFailure);
    }

    match vc_lock.tme_recv_rx.recv().await {
        Some(tme) => match tme {
            ToyManagementEvent::Sig(sig) => match sig {
                TmSig::Listening => {
                    vc_lock.running = RunningState::Running;
                    vc_lock.init_toy_update_handler().await;
                    Ok(())
                }
                TmSig::BindError => {
                    logerr!("Bind Error in TME sig: Sending shutdown signal!");

                    let _ = vc_lock
                        .tme_send_tx
                        .send(ToyManagementEvent::Sig(TmSig::StopListening));
                    vc_lock.running = RunningState::Stopped;
                    Err(VCFeError::EnableBindFailure)
                }
                _ => {
                    warn!("Got incorrect TME signal.");
                    Err(VCFeError::EnableFailure)
                }
            },
            _ => {
                warn!("Got ToyUpdate in vc_enable().");
                Err(VCFeError::EnableFailure)
            }
        },
        None => {
            warn!("Failed to recv from TME receiver.");
            Err(VCFeError::EnableFailure)
        }
    }
}

/// How recently data on VRChat's default port must have been used for
/// Settings to say so. VRChat only sends what changes, so allow some quiet.
const PASSED_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

/// What OSCQuery mode is doing, for Settings > Connection.
pub fn native_get_oscquery_status(vc_state: tauri::State<'_, VCStateMutex>) -> FeOscQueryStatus {
    let (oscquery, data) = {
        let vc_lock = vc_state.0.lock();
        (vc_lock.oscquery.clone(), vc_lock.osc_data.data())
    };
    let status = oscquery.status();
    FeOscQueryStatus {
        advertising: status.advertising,
        vrchat: status.vrchat.map(|addr| addr.to_string()),
        error: status.error,
        holding_default_port: status.holding_default_port,
        default_port_passed: oscquery.default_port_passed_within(PASSED_WITHIN),
        default_port_let_go: oscquery.default_port_let_go(),
        data,
    }
}

/// Lets go of VRChat's default port, or holds it again, and returns how it
/// stands then. The state isn't locked meanwhile.
pub async fn native_set_default_port_let_go(
    vc_state: tauri::State<'_, VCStateMutex>,
    let_go: bool,
) -> FeOscQueryStatus {
    let oscquery = vc_state.0.lock().oscquery.clone();
    oscquery.set_default_port_let_go(let_go).await;
    native_get_oscquery_status(vc_state)
}

pub async fn native_hedon_start_bt_scan(
    vc_state: tauri::State<'_, VCStateMutex>,
) -> Result<(), VCFeError> {
    #[cfg(target_os = "linux")]
    crate::util::bluez::forget_unused_devices();
    // Waits for Buttplug without holding the state lock, so panic, OSC and
    // the window aren't held up while Bluetooth is slow to answer
    let start = {
        let vc_lock = vc_state.0.lock();
        let Some(bpc) = vc_lock.bp_client.as_ref() else {
            return Err(VCFeError::ToyServiceNotRunning);
        };
        if let Err(e) = vc_lock
            .tme_send_tx
            .send(ToyManagementEvent::Sig(TmSig::StartListening(
                vc_lock.config.networking.clone(),
            )))
        {
            logerr!("Failed to send StartListening sig to tmh.");
            return Err(VCFeError::StartScanFailure(e.to_string()));
        }
        info!("StartListening sent to TMH. Trying to start scanning..");
        bpc.start_scanning()
    };

    if let Err(e) = start.await {
        logerr!("Failed to scan for bluetooth devices: {}", e);
        return Err(VCFeError::StartScanFailure(e.to_string()));
    }
    info!("Started Scanning..");
    scan::stop_after_scan_length(&vc_state.0.lock(), vc_state.0.clone());
    Ok(())
}

pub async fn native_hedon_stop_bt_scan(
    vc_state: tauri::State<'_, VCStateMutex>,
) -> Result<(), VCFeError> {
    let stop = match vc_state.0.lock().bp_client.as_ref() {
        Some(bpc) => bpc.stop_scanning(),
        None => return Err(VCFeError::ToyServiceNotRunning),
    };

    if let Err(e) = stop.await {
        logerr!("Failed to stop scan for bluetooth devices: {}", e);
        return Err(VCFeError::StopScanFailure(e.to_string()));
    }
    scan::scan_stopped();
    info!("Stopped Scanning..");
    Ok(())
}
