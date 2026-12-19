use btleplug::api::{Central, Manager as _};
use btleplug::platform::Manager;
use buttplug_client::ButtplugClient;
use buttplug_client_in_process::ButtplugInProcessClientConnectorBuilder;
use buttplug_server::device::ServerDeviceManagerBuilder;
use buttplug_server::ButtplugServerBuilder;
use buttplug_server_device_config::{
    load_protocol_configs, BaseDeviceIdentifier, DeviceConfigurationManager,
};
use buttplug_server_hwmgr_btleplug::BtlePlugCommunicationManagerBuilder;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use buttplug_server_hwmgr_lovense_dongle::LovenseHIDDongleCommunicationManagerBuilder;
use log::{error as logerr, info, trace, warn};

use crate::util::errors::UtilError;

/// Buttplug's protocol name for Lovense
const LOVENSE: &str = "lovense";

/// `dcm` without the Lovense protocol's defaults, the "Lovense Device" entry
/// Buttplug uses when it can't tell which model a Lovense device is (it
/// didn't answer in time, often on a weak signal, or a model Buttplug
/// doesn't know). Without it, connecting such a device fails: Buttplug
/// disconnects it, and the next scan tries it again. Known models are
/// untouched.
fn without_generic_lovense(dcm: &DeviceConfigurationManager) -> DeviceConfigurationManager {
    let mut definitions = dcm.base_device_definitions().clone();
    definitions.remove(&BaseDeviceIdentifier::new_default(LOVENSE));
    DeviceConfigurationManager::new(dcm.base_communication_specifiers().clone(), definitions)
}

#[allow(unused)]
pub async fn detect_btle_adapter() -> bool {
    let Ok(manager) = Manager::new().await else {
        logerr!("[-] Failed to create btle Manager.");
        return false;
    };
    let Ok(adapters) = manager.adapters().await else {
        warn!("No btle adapters detected");
        return false;
    };
    let Some(central) = adapters.into_iter().next() else {
        return false;
    };
    match central.adapter_info().await {
        Ok(info) => info!("[+] BTLE: {}", info),
        Err(e) => warn!(
            "Found a Bluetooth adapter but couldn't read its details: {}",
            e
        ),
    }
    true
}

/// Starts Hedon's own Buttplug server in-process (Bluetooth LE, plus the
/// Lovense USB dongle on Windows and Linux) and connects a client to it.
/// Without `allow_generic_lovense`, Lovense devices with no known model are
/// refused (see [`without_generic_lovense`]).
pub async fn vc_toy_client_server_init(
    client_name: &str,
    allow_generic_lovense: bool,
) -> Result<ButtplugClient, UtilError> {
    // Buttplug's built-in device list, no user config
    let dcm = match load_protocol_configs(&None, &None, false).and_then(|mut b| b.finish()) {
        Ok(dcm) => dcm,
        Err(e) => {
            logerr!("Couldn't load Buttplug's device configuration: {}", e);
            return Err(UtilError::BPIOInit);
        }
    };
    let dcm = if allow_generic_lovense {
        dcm
    } else {
        info!("Lovense devices with no known model are refused");
        without_generic_lovense(&dcm)
    };

    let mut device_manager_builder = ServerDeviceManagerBuilder::new(dcm);
    device_manager_builder.comm_manager(BtlePlugCommunicationManagerBuilder::default());
    trace!("Added BtlePlug comm manager");

    // Buttplug 12 dropped the serial (COM port) Lovense dongle manager; the
    // HID dongle is still supported
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        device_manager_builder.comm_manager(LovenseHIDDongleCommunicationManagerBuilder::default());
        trace!("Added Lovense HID dongle manager");
    }

    let sdm = match device_manager_builder.finish() {
        Ok(sdm) => sdm,
        Err(_) => return Err(UtilError::BPIOInit),
    };

    let server_builder = ButtplugServerBuilder::new(sdm);
    let server = match server_builder.finish() {
        Ok(server) => server,
        Err(_) => return Err(UtilError::BPIOInit),
    };

    /*
     * Possibly add support to mutate the Hedon internal state to use websocket connector for Intiface Central / other websocket server implementations.
     * Adding support for this would involve shutting down all handlers and completely recreating the internal Hedon state with a new ButtplugClient
     * Making HedonState initialization modular would probably be a good idea.
     */

    let connector = ButtplugInProcessClientConnectorBuilder::default()
        .server(server)
        .finish();

    let client = ButtplugClient::new(client_name);
    if (client.connect(connector).await).is_err() {
        return Err(UtilError::BPIOInit);
    }
    Ok(client)
}

#[cfg(test)]
mod tests {
    use super::*;
    use buttplug_server_device_config::UserDeviceIdentifier;

    /// Buttplug's built-in device list
    fn built_in() -> DeviceConfigurationManager {
        load_protocol_configs(&None, &None, false)
            .and_then(|mut b| b.finish())
            .unwrap()
    }

    fn lovense(model: Option<&str>) -> UserDeviceIdentifier {
        UserDeviceIdentifier::new("AA:BB", LOVENSE, &model.map(str::to_owned))
    }

    #[test]
    fn lovense_devices_with_no_known_model_are_refused_and_known_ones_kept() {
        // Buttplug names an unidentified one "Lovense Device"
        let all = built_in();
        let generic = all.device_definition(&lovense(None)).unwrap();
        assert_eq!(generic.name(), "Lovense Device");
        assert!(all.device_definition(&lovense(Some("XYZ"))).is_some());

        let refused = without_generic_lovense(&built_in());
        // Not answering in time, or a model Buttplug doesn't know
        assert!(refused.device_definition(&lovense(None)).is_none());
        assert!(refused.device_definition(&lovense(Some("XYZ"))).is_none());
        // A Lush 3 ("S") and other protocols still connect
        assert!(refused.device_definition(&lovense(Some("S"))).is_some());
        assert_eq!(
            refused.base_device_definitions().len(),
            all.base_device_definitions().len() - 1
        );
    }
}
