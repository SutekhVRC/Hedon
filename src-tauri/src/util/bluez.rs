/*
 * Linux: clears BlueZ's leftover entries for toys before a scan.
 *
 * A toy BlueZ has connected to stays on its device list after it's gone.
 * When it was turned off without saying goodbye, that entry can keep the
 * scan from finding it again until it's been off a while (BlueZ never
 * passes it on). `bluetoothctl remove` fixes it at once, so before each
 * scan Hedon removes the entries no one is using: not connected, not
 * paired, not trusted. Paired devices such as headphones are left alone,
 * and anything removed is simply found again by the next scan.
 */

use std::{collections::HashMap, time::Duration};

use dbus::{
    arg::{PropMap, RefArg},
    blocking::Connection,
    Path,
};
use log::{info, warn};

const BLUEZ: &str = "org.bluez";
const DEVICE: &str = "org.bluez.Device1";
const ADAPTER: &str = "org.bluez.Adapter1";
const TIMEOUT: Duration = Duration::from_secs(1);

type Objects = HashMap<Path<'static>, HashMap<String, PropMap>>;

/// Removes BlueZ's entries for devices no one is using (see the top).
pub fn forget_unused_devices() {
    match forget() {
        Ok(0) => {}
        Ok(n) => info!("Bluetooth: cleared {n} unused device(s) from BlueZ before the scan"),
        Err(e) => warn!("Bluetooth: couldn't clear unused devices from BlueZ: {e}"),
    }
}

fn forget() -> Result<usize, dbus::Error> {
    let conn = Connection::new_system()?;
    let root = conn.with_proxy(BLUEZ, "/", TIMEOUT);
    let (objects,): (Objects,) = root.method_call(
        "org.freedesktop.DBus.ObjectManager",
        "GetManagedObjects",
        (),
    )?;
    let mut removed = 0;
    for (path, adapter) in unused(&objects) {
        let adapter = conn.with_proxy(BLUEZ, adapter, TIMEOUT);
        match adapter.method_call::<(), _, _, _>(ADAPTER, "RemoveDevice", (path.clone(),)) {
            Ok(()) => removed += 1,
            Err(e) => warn!("Bluetooth: couldn't clear {path}: {e}"),
        }
    }
    Ok(removed)
}

/// Each unused device's path and its adapter's.
fn unused(objects: &Objects) -> Vec<(Path<'static>, Path<'static>)> {
    objects
        .iter()
        .filter_map(|(path, interfaces)| {
            let device = interfaces.get(DEVICE)?;
            let flag = |name: &str| {
                device
                    .get(name)
                    .and_then(|v| v.0.as_i64())
                    .is_some_and(|v| v != 0)
            };
            if flag("Connected") || flag("Paired") || flag("Trusted") || flag("Bonded") {
                return None;
            }
            let adapter = device.get("Adapter")?.0.as_str()?;
            Some((path.clone(), Path::new(adapter.to_string()).ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::Variant;

    fn device(connected: bool, paired: bool) -> HashMap<String, PropMap> {
        let mut props = PropMap::new();
        props.insert("Connected".into(), Variant(Box::new(connected)));
        props.insert("Paired".into(), Variant(Box::new(paired)));
        props.insert("Trusted".into(), Variant(Box::new(false)));
        props.insert(
            "Adapter".into(),
            Variant(Box::new(Path::from("/org/bluez/hci0"))),
        );
        HashMap::from([(DEVICE.to_string(), props)])
    }

    #[test]
    fn only_unused_devices_are_cleared() {
        let path = |s: &str| Path::new(format!("/org/bluez/hci0/{s}")).unwrap();
        let objects: Objects = HashMap::from([
            (path("dev_gone_toy"), device(false, false)),
            (path("dev_live_toy"), device(true, false)),
            (path("dev_headphones"), device(false, true)),
            (Path::from("/org/bluez/hci0"), HashMap::new()),
        ]);
        let cleared = unused(&objects);
        assert_eq!(cleared.len(), 1);
        assert_eq!(cleared[0].0, path("dev_gone_toy"));
        assert_eq!(cleared[0].1, Path::from("/org/bluez/hci0"));
    }
}
