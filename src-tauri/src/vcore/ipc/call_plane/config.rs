//! Reading, saving and resetting Hedon's settings, and the toy connection.

use super::*;

/// main.rs sets the app handle before the window opens, so before any command.
const APP_HANDLE_SET: &str = "the app handle is set at startup, before any command";

pub fn native_get_hedon_config(vc_state: tauri::State<'_, VCStateMutex>) -> FeHedonConfig {
    let config = {
        let vc_lock = vc_state.0.lock();
        vc_lock.config.clone()
    };

    FeHedonConfig {
        networking: config.networking.to_fe(),
        scan_on_disconnect: config.scan_on_disconnect,
        minimize_on_exit: config.minimize_on_exit,
        start_minimized: config.start_minimized,
        desktop_notifications: config.desktop_notifications,
        show_toy_advanced: config.show_toy_advanced,
        show_feature_advanced: config.show_feature_advanced,
        master_intensity: config.master_intensity,
        scan_length: config.scan_length,
        theme: config.theme,
        auto_enable_on_scan: config.auto_enable_on_scan,
        sidebar_collapsed: config.sidebar_collapsed,
        panel_opacity: config.panel_opacity,
        background_art: config.background_art,
        window_frame: config.window_frame,
        tour_seen: config.tour_seen,
        allow_generic_lovense: config.allow_generic_lovense,
    }
}

/// `value` kept between `min` and `max`; NaN or infinite gives `max`
fn within(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        max
    }
}

pub fn native_set_hedon_config(
    vc_state: tauri::State<'_, VCStateMutex>,
    fe_vc_config: FeHedonConfig,
) -> Result<(), VCFeError> {
    info!("Got fe_vc_config: {:?}", fe_vc_config);
    let bind = match SocketAddrV4::from_str(&fe_vc_config.networking.bind) {
        Ok(sa) => sa,
        Err(_e) => return Err(VCFeError::InvalidBindEndpoint),
    };

    let remote = match SocketAddrV4::from_str(&fe_vc_config.networking.remote) {
        Ok(sa) => sa,
        Err(_e) => return Err(VCFeError::InvalidRemoteEndpoint),
    };

    let mode = match fe_vc_config.networking.mode {
        FeOscMode::OscQuery => OscMode::OscQuery,
        FeOscMode::Manual => OscMode::Manual,
    };

    let config = {
        let mut vc_lock = vc_state.0.lock();
        let old_listen = vc_lock.config.networking.listen_addr();
        let old_mode = vc_lock.config.networking.mode();
        vc_lock.config.networking.bind = bind;
        vc_lock.config.networking.remote = remote;
        vc_lock.config.networking.mode = Some(mode);
        // Switching to OSCQuery picks its port the first time
        vc_lock.config.networking.settle();
        // Applies straight away: OSCQuery advertising starts or stops, and
        // the off-state listener moves to the new address (while on, the
        // frontend turns Hedon off first, so the next session uses it)
        let new_listen = vc_lock.config.networking.listen_addr();
        if vc_lock.config.networking.mode() != old_mode || new_listen != old_listen {
            vc_lock.apply_oscquery();
        }
        if new_listen != old_listen {
            vc_lock.restart_disabled_listener();
        }
        vc_lock.config.scan_on_disconnect = fe_vc_config.scan_on_disconnect;
        vc_lock.config.minimize_on_exit = fe_vc_config.minimize_on_exit;
        vc_lock.config.start_minimized = fe_vc_config.start_minimized;
        vc_lock.config.desktop_notifications = fe_vc_config.desktop_notifications;
        vc_lock.config.show_toy_advanced = fe_vc_config.show_toy_advanced;
        vc_lock.config.show_feature_advanced = fe_vc_config.show_feature_advanced;
        let master_intensity = if fe_vc_config.master_intensity.is_finite() {
            fe_vc_config.master_intensity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        vc_lock.config.master_intensity = master_intensity;
        vc_lock.config.scan_length = fe_vc_config.scan_length.min(MAX_SCAN_LENGTH);
        vc_lock.config.theme = fe_vc_config.theme;
        vc_lock.config.auto_enable_on_scan = fe_vc_config.auto_enable_on_scan;
        vc_lock.config.sidebar_collapsed = fe_vc_config.sidebar_collapsed;
        vc_lock.config.panel_opacity = within(fe_vc_config.panel_opacity, MIN_PANEL_OPACITY, 1.0);
        vc_lock.config.background_art = within(fe_vc_config.background_art, 0.0, 1.0);
        vc_lock.config.window_frame = fe_vc_config.window_frame;
        vc_lock.config.tour_seen = fe_vc_config.tour_seen;
        // Hedon's own toy service is made with it, so it starts again
        if vc_lock.config.allow_generic_lovense != fe_vc_config.allow_generic_lovense {
            vc_lock.config.allow_generic_lovense = fe_vc_config.allow_generic_lovense;
            vc_lock.restart_local_toy_service();
        }
        // Applies straight away, including to toys that are already running
        vc_lock.safety.set_intensity(master_intensity);

        vc_lock.config.clone()
    };

    let app_handle = {
        let vc_lock = vc_state.0.lock();
        vc_lock.app_handle.clone().expect(APP_HANDLE_SET)
    };

    match save_config(config, &app_handle) {
        Ok(()) => Ok(()),
        Err(e) => match e {
            HedonConfigError::SerializeError => Err(VCFeError::SerializeFailure),
            HedonConfigError::WriteFailure => Err(VCFeError::WriteFailure),
            HedonConfigError::ConfigDirFail => Err(VCFeError::ConfigDirFailure),
        },
    }
}

/// The toy connection setting and how it's doing, for Settings.
#[derive(Serialize, Debug, Clone, TS)]
#[ts(export)]
pub struct FeToyConnectionState {
    pub connection: ToyConnection,
    pub status: ToyServiceStatus,
    /// Intiface addresses that connected before, newest first.
    pub saved: Vec<SavedAddress>,
}

pub fn native_get_toy_connection(vc_state: tauri::State<'_, VCStateMutex>) -> FeToyConnectionState {
    let vc_lock = vc_state.0.lock();
    let status = vc_lock.toy_service_status.lock().clone();
    FeToyConnectionState {
        connection: vc_lock.config.toy_connection.clone(),
        status,
        saved: vc_lock.config.intiface_addresses.clone(),
    }
}

/// Saves the user's edits to the remembered Intiface addresses (renames and
/// removals). Returns the list as saved (tidied).
pub fn native_set_saved_intiface_addresses(
    vc_state: tauri::State<'_, VCStateMutex>,
    addresses: Vec<SavedAddress>,
) -> Result<Vec<SavedAddress>, VCFeError> {
    let addresses =
        crate::util::toy_service::tidy_saved(addresses).map_err(VCFeError::InvalidToyConnection)?;
    let (config, app_handle) = {
        let mut vc_lock = vc_state.0.lock();
        vc_lock.config.intiface_addresses = addresses.clone();
        (
            vc_lock.config.clone(),
            vc_lock.app_handle.clone().expect(APP_HANDLE_SET),
        )
    };
    save_config(config, &app_handle).map_err(|e| match e {
        HedonConfigError::SerializeError => VCFeError::SerializeFailure,
        HedonConfigError::WriteFailure => VCFeError::WriteFailure,
        HedonConfigError::ConfigDirFail => VCFeError::ConfigDirFailure,
    })?;
    Ok(addresses)
}

/// Saves the toy connection and switches to it straight away (toys on the
/// old connection leave). Returns the setting as saved (tidied).
pub fn native_set_toy_connection(
    vc_state: tauri::State<'_, VCStateMutex>,
    connection: ToyConnection,
) -> Result<ToyConnection, VCFeError> {
    let connection = connection
        .normalized()
        .map_err(VCFeError::InvalidToyConnection)?;
    let (config, app_handle) = {
        let mut vc_lock = vc_state.0.lock();
        vc_lock.config.toy_connection = connection.clone();
        // Chosen by the user: remember its address once it connects
        vc_lock.remember_next_connection = true;
        vc_lock.set_toy_connection(connection.clone());
        (
            vc_lock.config.clone(),
            vc_lock.app_handle.clone().expect(APP_HANDLE_SET),
        )
    };
    save_config(config, &app_handle).map_err(|e| match e {
        HedonConfigError::SerializeError => VCFeError::SerializeFailure,
        HedonConfigError::WriteFailure => VCFeError::WriteFailure,
        HedonConfigError::ConfigDirFail => VCFeError::ConfigDirFailure,
    })?;
    Ok(connection)
}

/// Puts every app setting back to its default and saves. Toy settings are
/// separate and untouched.
///
/// The OSCQuery port is kept: VRChat ignores mDNS goodbyes and keeps sending
/// to a port it has found, so moving it would leave VRChat sending to a
/// closed port. The frontend turns Hedon off first, like a port change.
pub fn native_reset_hedon_config(
    vc_state: tauri::State<'_, VCStateMutex>,
) -> Result<(), VCFeError> {
    info!("Resetting Hedon settings to defaults");
    let (config, app_handle) = {
        let mut vc_lock = vc_state.0.lock();
        let old_listen = vc_lock.config.networking.listen_addr();
        let old_mode = vc_lock.config.networking.mode();

        let config = reset_config(&vc_lock.config);
        vc_lock.config = config;

        let new_listen = vc_lock.config.networking.listen_addr();
        if vc_lock.config.networking.mode() != old_mode || new_listen != old_listen {
            vc_lock.apply_oscquery();
        }
        if new_listen != old_listen {
            vc_lock.restart_disabled_listener();
        }
        let intensity = vc_lock.config.master_intensity;
        vc_lock.safety.set_intensity(intensity);
        // Back to this computer's Bluetooth, if it was on Intiface
        let connection = vc_lock.config.toy_connection.clone();
        vc_lock.set_toy_connection(connection);

        (
            vc_lock.config.clone(),
            vc_lock.app_handle.clone().expect(APP_HANDLE_SET),
        )
    };

    save_config(config, &app_handle).map_err(|e| match e {
        HedonConfigError::SerializeError => VCFeError::SerializeFailure,
        HedonConfigError::WriteFailure => VCFeError::WriteFailure,
        HedonConfigError::ConfigDirFail => VCFeError::ConfigDirFailure,
    })
}

/// The default config, keeping `current`'s OSCQuery port (and picking one if
/// there's none yet)
fn reset_config(current: &HedonConfig) -> HedonConfig {
    let mut config = HedonConfig::default();
    config.networking.oscquery_port = current.networking.oscquery_port;
    // A list to pick from, not a setting: kept, so nobody types them again
    config.intiface_addresses = current.intiface_addresses.clone();
    // Not a setting either: a reset doesn't start the tour again
    config.tour_seen = current.tour_seen;
    config.networking.settle();
    config
}

#[cfg(test)]
mod reset_tests {
    use super::*;
    use crate::osc::OscMode;

    #[test]
    fn reset_restores_defaults_but_keeps_the_oscquery_port() {
        let mut current = HedonConfig::default();
        current.networking.mode = Some(OscMode::Manual);
        current.networking.bind = "127.0.0.1:9101".parse().unwrap();
        current.networking.oscquery_port = Some(10042);
        current.master_intensity = 0.3;
        current.theme = "other".to_owned();
        current.sidebar_collapsed = true;
        current.tour_seen = true;

        let reset = reset_config(&current);
        assert_eq!(reset.networking.mode(), OscMode::OscQuery);
        assert_eq!(
            reset.networking.bind,
            HedonConfig::default().networking.bind
        );
        assert_eq!(reset.networking.oscquery_port, Some(10042));
        assert_eq!(reset.master_intensity, 1.0);
        assert_eq!(reset.theme, HedonConfig::default().theme);
        assert!(!reset.sidebar_collapsed);
        assert!(reset.tour_seen);
    }

    #[test]
    fn reset_keeps_the_saved_intiface_addresses() {
        let current = HedonConfig {
            toy_connection: ToyConnection::Intiface {
                address: "ws://192.168.1.20:12345".into(),
            },
            intiface_addresses: vec![SavedAddress {
                address: "ws://192.168.1.20:12345".into(),
                name: "Phone".into(),
            }],
            ..Default::default()
        };

        let reset = reset_config(&current);
        assert_eq!(reset.toy_connection, ToyConnection::Local);
        assert_eq!(reset.intiface_addresses, current.intiface_addresses);
    }
}
