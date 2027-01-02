//! Changing a toy's settings, and testing toys and inputs without VRChat.

use super::*;

pub fn native_alter_toy(
    vc_state: tauri::State<'_, VCStateMutex>,
    app_handle: tauri::AppHandle,
    altered: VCToy,
) -> Result<(), ToyAlterError> {
    let alter_clone = altered.clone();
    // The change still reaches the running toy; it just won't survive a restart
    if let Err(e) = altered.save_toy_config() {
        vc_state.0.lock().reporter.warning(
            "toys",
            "save_toy_config",
            format!(
                "Couldn't save {}'s settings: {e} The change applies until Hedon restarts.",
                altered.toy_name
            ),
        );
    }
    debug!("Altered toy config: {:#?}", altered);

    let send_res = {
        let vc_lock = vc_state.0.lock();
        let res = vc_lock
            .tme_send_tx
            .send(ToyManagementEvent::Tu(ToyUpdate::AlterToy(altered)));
        emit_toy_event(&app_handle, FeToyEvent::Update(alter_clone.to_fe()));
        res
    };

    match send_res {
        Ok(()) => Ok(()),
        Err(_e) => Err(ToyAlterError::TMESendFailure),
    }
}

/// Loads every toy's settings again from wherever they're kept now (see
/// toy_location.rs), e.g. after the avatar changed: connected toys use them
/// straight away (a fresh graph, as when they're edited), and the window
/// shows them, saved toys too. Nothing is saved.
pub fn native_reload_toy_settings(app_handle: &tauri::AppHandle) {
    let state = app_handle.state::<VCStateMutex>();
    let mut vc_lock = state.0.lock();
    let reloaded: Vec<VCToy> = vc_lock
        .toy_manager_mut()
        .online_toys
        .values_mut()
        .filter_map(|toy| toy.reload_toy_config().then(|| toy.clone()))
        .collect();
    for toy in reloaded {
        info!("Reloaded {}'s settings", toy.toy_name);
        emit_toy_event(app_handle, FeToyEvent::Update(toy.to_fe()));
        if vc_lock
            .tme_send_tx
            .send(ToyManagementEvent::Tu(ToyUpdate::AlterToy(toy)))
            .is_err()
        {
            warn!("Couldn't apply reloaded toy settings: the toy handler has stopped");
        }
    }
    match vc_lock.toy_manager_mut().sync_frontend(true) {
        Ok(saved) => {
            for toy in saved {
                emit_toy_event(app_handle, FeToyEvent::Update(toy));
            }
        }
        Err(e) => warn!("Couldn't reload saved toys' settings: {:?}", e),
    }
    emit_toy_event(app_handle, FeToyEvent::Reloaded);
}

/// Clears VRChat's saved avatar OSC configs. Returns the OSC folders that
/// were cleared (see util/vrchat_osc.rs).
pub fn native_clear_osc_config() -> Result<Vec<String>, HedonFSError> {
    crate::util::vrchat_osc::clear_osc_configs()
}

pub fn native_simulate_device_feature(
    vc_state: tauri::State<'_, VCStateMutex>,
    toy_id: u32,
    feature_index: u32,
    feature_type: FeVCFeatureType,
    float_level: f64,
    stop: bool,
) {
    let vc_toys = {
        let vc_lock = vc_state.0.lock();
        vc_lock.toy_manager().online_toys.clone()
    };

    let toy = match vc_toys.get(&toy_id) {
        Some(toy) => toy,
        None => return,
    }
    .clone();

    // Need to filter between ScalarCmd's and non ScalarCmd's
    for feature in toy.parsed_toy_features.features.clone() {
        // Check that feature index and feature type are the same.
        // Have to do this due to feature type separation between FE and BE. And buttplug IO mixing scalar rotator and normal rotator commands.
        // Could make this a bit simpler by creating ScalarTYPE types and converting their names in the frontend.
        if feature.feature_index == feature_index
            && (feature.feature_type == feature_type
                || feature.feature_type == VCFeatureType::ScalarRotator
                    && feature_type == FeVCFeatureType::Rotator)
        {
            let handle_clone = toy.device_handle.clone();
            {
                let vc_lock = vc_state.0.lock();
                // Add stop flag bc FE invoke simulation: diff between stop & idle.
                if feature.feature_type == VCFeatureType::Linear {
                    if stop {
                        debug!("Stopping stroker test.");
                        stop_stroke_test(toy_id, feature.feature_index);
                        // The test moved the toy without its graph knowing:
                        // once it has stopped, a fresh graph sends it where
                        // its input says (e.g. the idle position)
                        let tx = vc_lock.tme_send_tx.clone();
                        let toy = toy.clone();
                        vc_lock.async_rt.spawn(async move {
                            let _ = handle_clone.stop().await;
                            let _ = tx.send(ToyManagementEvent::Tu(ToyUpdate::AlterToy(toy)));
                        });
                    } else {
                        stroke_test(
                            &vc_lock.async_rt,
                            toy_id,
                            handle_clone,
                            toy.layout.clone(),
                            feature.clone(),
                            float_level,
                            vc_lock.safety.clone(),
                        );
                    }
                } else if stop {
                    debug!("Stopping toy feature.");
                    // Sleep to allow the Alter Toy to populate the runtime before sending the stop command
                    thread::sleep(Duration::from_millis(500));
                    vc_lock.async_rt.spawn(handle_clone.stop());
                } else {
                    debug!("Sending simulate command!");
                    vc_lock.async_rt.spawn(command_toy(
                        handle_clone,
                        toy.layout.clone(),
                        feature.feature_type,
                        float_level,
                        feature.feature_index,
                        feature.flip_input_float,
                        feature.feature_levels,
                        vc_lock.safety.clone(),
                    ));
                }
            }
            return;
        }
    }
}

/* Leaving this here in case of future use
 *

pub fn native_simulate_feature_osc_input(vc_state: tauri::State<'_, VCStateMutex>, simulated_param_address: String, simulated_param_value: f32) {

    let osc_buf = match encoder::encode(&OscPacket::Message(OscMessage {
        addr: simulated_param_address.clone(),
        args: vec![OscType::Float(simulated_param_value)],
    })) {
        Ok(buf) => buf,
        Err(_e) => return,
    };

    let simulation_sock = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        Ok(sim_sock) => sim_sock,
        Err(_e) => return,
    };

    let self_osc_bind_address = {
        let vc_config = vc_state.0.lock();
        vc_config.config.networking.bind
    };

    let _ = simulation_sock.send_to(&osc_buf, self_osc_bind_address);
    std::thread::sleep(std::time::Duration::from_secs(1));

    let osc_buf = match encoder::encode(&OscPacket::Message(OscMessage {
        addr: simulated_param_address,
        args: vec![OscType::Float(0.0)],
    })) {
        Ok(buf) => buf,
        Err(_e) => return,
    };

    let _ = simulation_sock.send_to(&osc_buf, self_osc_bind_address);
}
 *
 */
