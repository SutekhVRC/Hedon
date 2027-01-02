use crate::util::toy_service::{SavedAddress, ToyConnection, ToyServiceStatus};
use log::{debug, error as logerr, info, trace, warn};
use serde::Serialize;
use std::{fs, net::SocketAddrV4, str::FromStr, thread, time::Duration};
use tauri::Manager;
use ts_rs::TS;

use crate::{
    frontend::frontend_types::{
        FeHedonConfig, FeOscMode, FeOscQueryStatus, FeToyEvent, FeVCFeatureType,
    },
    osc::{OSCNetworking, OscMode},
    toy_handling::{
        toy_command_processor::{command_toy, stop_stroke_test, stroke_test},
        toyops::{VCFeatureType, VCToy},
    },
    util::fs::{build_path_file, get_config_dir},
    vcore::{
        config::app::{HedonConfig, MAX_SCAN_LENGTH, MIN_PANEL_OPACITY},
        errors::{
            backend::{HedonConfigError, HedonFSError, ToyAlterError},
            frontend::VCFeError,
            VcoreError,
        },
        ipc::emit_plane::emit_toy_event,
        scan,
        state::{HedonState, RunningState, VCStateMutex},
    },
};

#[derive(Clone, Debug)]
pub enum ToyUpdate {
    AlterToy(VCToy),
    RemoveToy(u32),
    AddToy(VCToy),
}

#[derive(Debug)]
pub enum TmSig {
    StopListening,
    StartListening(OSCNetworking),
    TMHReset,
    /*
    Running,
    Stopped,
    */
    Listening,
    BindError,
}

#[derive(Debug)]
pub enum ToyManagementEvent {
    Tu(ToyUpdate),
    Sig(TmSig),
}

pub(crate) fn save_config(
    config: HedonConfig,
    app_handle: &tauri::AppHandle,
) -> Result<(), HedonConfigError> {
    let json_config_str = match serde_json::to_string(&config) {
        Ok(s) => s,
        Err(_e) => {
            logerr!("[!] Failed to serialize HedonConfig into a String.");
            return Err(HedonConfigError::SerializeError);
        }
    };

    let config_dir = match get_config_dir(app_handle) {
        Ok(d) => d,
        Err(_) => return Err(HedonConfigError::ConfigDirFail),
    };

    let vc_config_file = build_path_file(&[&config_dir, "Config.json"]);

    match fs::write(vc_config_file, json_config_str) {
        Ok(()) => {}
        Err(_e) => {
            logerr!("[!] Failure writing Hedon config.");
            return Err(HedonConfigError::WriteFailure);
        }
    }
    Ok(())
}

mod config;
mod session;
mod toys;

pub use config::*;
pub use session::*;
pub use toys::*;
