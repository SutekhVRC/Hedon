//! A fake Lovense Solace Pro for tests: Buttplug finds it like the real one
//! over Bluetooth (name `LVS-B12`, Lovense's service, `DeviceType;`
//! answered with `BA:73:...;`), and it records every message it's sent. So
//! Hedon's own Test and panic run through the real Buttplug server and
//! Lovense code, and the test can see exactly what reached the "toy".

use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use buttplug_client::{ButtplugClient, ButtplugClientDevice, ButtplugClientEvent};
use buttplug_client_in_process::ButtplugInProcessClientConnectorBuilder;
use buttplug_core::{errors::ButtplugDeviceError, ButtplugResultFuture};
use buttplug_server::{
    device::{
        hardware::{
            communication::{
                HardwareCommunicationManager, HardwareCommunicationManagerBuilder,
                HardwareCommunicationManagerEvent,
            },
            Hardware, HardwareConnector, HardwareEvent, HardwareInternal, HardwareReadCmd,
            HardwareReading, HardwareSpecializer, HardwareSubscribeCmd, HardwareUnsubscribeCmd,
            HardwareWriteCmd,
        },
        ServerDeviceManagerBuilder,
    },
    ButtplugServerBuilder,
};
use buttplug_server_device_config::{
    load_protocol_configs, BluetoothLESpecifier, Endpoint, ProtocolCommunicationSpecifier,
};
use futures::{future, FutureExt, StreamExt};
use parking_lot::Mutex;
use tokio::sync::{broadcast, mpsc::Sender};

const NAME: &str = "LVS-B12";
const ADDRESS: &str = "FA:KE:00:00:00:01";
const SERVICE: &str = "42410001-0023-4bd4-bbd5-a6920e4c5653";

/// What the fake toy was sent: (when, the message as text).
#[derive(Clone, Default)]
pub struct Sent(Arc<Mutex<Vec<(Instant, String)>>>);

impl Sent {
    fn push(&self, text: String) {
        self.0.lock().push((Instant::now(), text));
    }

    /// Everything sent from `since`, with seconds from `since`.
    pub fn since(&self, since: Instant) -> Vec<(f64, String)> {
        self.0
            .lock()
            .iter()
            .filter(|(t, _)| *t >= since)
            .map(|(t, s)| (t.duration_since(since).as_secs_f64(), s.clone()))
            .collect()
    }
}

struct FakeSolace {
    events: broadcast::Sender<HardwareEvent>,
    sent: Sent,
}

impl HardwareInternal for FakeSolace {
    fn event_stream(&self) -> broadcast::Receiver<HardwareEvent> {
        self.events.subscribe()
    }

    fn disconnect(&self) -> future::BoxFuture<'static, Result<(), ButtplugDeviceError>> {
        let _ = self
            .events
            .send(HardwareEvent::Disconnected(ADDRESS.into()));
        future::ready(Ok(())).boxed()
    }

    fn read_value(
        &self,
        msg: &HardwareReadCmd,
    ) -> future::BoxFuture<'static, Result<HardwareReading, ButtplugDeviceError>> {
        future::ready(Ok(HardwareReading::new(msg.endpoint(), &[]))).boxed()
    }

    fn write_value(
        &self,
        msg: &HardwareWriteCmd,
    ) -> future::BoxFuture<'static, Result<(), ButtplugDeviceError>> {
        let text = String::from_utf8_lossy(msg.data()).into_owned();
        self.sent.push(text.clone());
        // Answer like the real toy did in the probe
        let reply: Option<&[u8]> = match text.as_str() {
            "DeviceType;" => Some(b"BA:73:000000000001;"),
            "Battery;" => Some(b"80;"),
            _ => None,
        };
        if let Some(reply) = reply {
            let _ = self.events.send(HardwareEvent::Notification(
                ADDRESS.into(),
                Endpoint::Rx,
                reply.to_vec(),
            ));
        }
        future::ready(Ok(())).boxed()
    }

    fn subscribe(
        &self,
        _msg: &HardwareSubscribeCmd,
    ) -> future::BoxFuture<'static, Result<(), ButtplugDeviceError>> {
        future::ready(Ok(())).boxed()
    }

    fn unsubscribe(
        &self,
        _msg: &HardwareUnsubscribeCmd,
    ) -> future::BoxFuture<'static, Result<(), ButtplugDeviceError>> {
        future::ready(Ok(())).boxed()
    }
}

struct Connector {
    toy: Option<FakeSolace>,
}

impl fmt::Debug for Connector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("fake Solace Pro")
    }
}

fn specifier() -> ProtocolCommunicationSpecifier {
    ProtocolCommunicationSpecifier::BluetoothLE(BluetoothLESpecifier::new_from_device(
        NAME,
        &Default::default(),
        &[SERVICE.parse().unwrap()],
    ))
}

#[async_trait]
impl HardwareConnector for Connector {
    fn specifier(&self) -> ProtocolCommunicationSpecifier {
        specifier()
    }

    async fn connect(&mut self) -> Result<Box<dyn HardwareSpecializer>, ButtplugDeviceError> {
        Ok(Box::new(Specializer {
            toy: self.toy.take(),
        }))
    }
}

struct Specializer {
    toy: Option<FakeSolace>,
}

#[async_trait]
impl HardwareSpecializer for Specializer {
    async fn specialize(
        &mut self,
        _specifiers: &[ProtocolCommunicationSpecifier],
    ) -> Result<Hardware, ButtplugDeviceError> {
        let toy = self
            .toy
            .take()
            .ok_or(ButtplugDeviceError::DeviceConnectionError(
                "fake Solace Pro already taken".into(),
            ))?;
        Ok(Hardware::new(
            NAME,
            ADDRESS,
            &[Endpoint::Tx, Endpoint::Rx],
            &None,
            false,
            Box::new(toy),
        ))
    }
}

struct Manager {
    sender: Sender<HardwareCommunicationManagerEvent>,
    sent: Sent,
}

impl HardwareCommunicationManager for Manager {
    fn name(&self) -> &'static str {
        "FakeSolace"
    }

    fn start_scanning(&mut self) -> ButtplugResultFuture {
        let sender = self.sender.clone();
        let (events, _) = broadcast::channel(256);
        let toy = FakeSolace {
            events,
            sent: self.sent.clone(),
        };
        async move {
            let _ = sender
                .send(HardwareCommunicationManagerEvent::DeviceFound {
                    name: NAME.into(),
                    address: ADDRESS.into(),
                    creator: Box::new(Connector { toy: Some(toy) }),
                })
                .await;
            let _ = sender
                .send(HardwareCommunicationManagerEvent::ScanningFinished)
                .await;
            Ok(())
        }
        .boxed()
    }

    fn stop_scanning(&mut self) -> ButtplugResultFuture {
        future::ready(Ok(())).boxed()
    }

    fn can_scan(&self) -> bool {
        true
    }
}

struct Builder(Sent);

impl HardwareCommunicationManagerBuilder for Builder {
    fn finish(
        &mut self,
        sender: Sender<HardwareCommunicationManagerEvent>,
    ) -> Box<dyn HardwareCommunicationManager> {
        Box::new(Manager {
            sender,
            sent: self.0.clone(),
        })
    }
}

/// A Buttplug client connected to a server whose only toy is the fake
/// Solace Pro, once it's connected; and what the toy is sent.
pub async fn connect() -> (ButtplugClient, Arc<ButtplugClientDevice>, Sent) {
    let dcm = load_protocol_configs(&None, &None, false)
        .and_then(|mut b| b.finish())
        .unwrap();
    let sent = Sent::default();
    let mut devices = ServerDeviceManagerBuilder::new(dcm);
    devices.comm_manager(Builder(sent.clone()));
    let server = ButtplugServerBuilder::new(devices.finish().unwrap())
        .finish()
        .unwrap();
    let connector = ButtplugInProcessClientConnectorBuilder::default()
        .server(server)
        .finish();
    let client = ButtplugClient::new("fake toy test");
    let mut events = client.event_stream();
    client.connect(connector).await.unwrap();
    client.start_scanning().await.unwrap();
    let device = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(ButtplugClientEvent::DeviceAdded(device)) = events.next().await {
                return device;
            }
        }
    })
    .await
    .expect("the fake Solace Pro connects");
    (client, Arc::new(device), sent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy_handling::{
        toy_command_processor::{stop_stroke_test, stroke_test},
        toyops::{VCFeatureType, VCToyFeature},
    };
    use hedon_core::{modules::buttplug::LegacyLayout, SafetyLayer};

    fn show(label: &str, sent: &[(f64, String)]) {
        println!("--- {label}");
        for (t, s) in sent {
            println!("  {t:6.3}s  {s}");
        }
    }

    fn fsetsite_after(sent: &[(f64, String)], seconds: f64) -> Vec<(f64, String)> {
        sent.iter()
            .filter(|(t, s)| *t > seconds && s.starts_with("FSetSite"))
            .cloned()
            .collect()
    }

    /// What the Solace Pro is sent when Hedon's stroker Test is switched
    /// off, and on panic, through the real Buttplug server and Lovense code.
    #[test]
    fn the_solace_pro_stops_on_test_off_and_panic() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let (client, device, sent) = rt.block_on(connect());
        println!("connected: {}", device.name());
        let layout = LegacyLayout::of(&device);
        assert_eq!(layout.linears.len(), 1, "a stroker: {layout:?}");
        let feature = VCToyFeature::new(Vec::new(), 0, VCFeatureType::Linear);
        let safety = SafetyLayer::default();

        // Test on, then off as the Test switch does (call_plane.rs)
        let start = Instant::now();
        stroke_test(
            &rt,
            1,
            device.clone(),
            layout.clone(),
            feature.clone(),
            0.5,
            safety.clone(),
        );
        std::thread::sleep(Duration::from_secs(2));
        let stop = Instant::now();
        stop_stroke_test(1, 0);
        rt.block_on(device.stop()).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        show(
            "Test on",
            &sent
                .since(start)
                .into_iter()
                .filter(|(t, _)| *t < 2.0)
                .collect::<Vec<_>>(),
        );
        let after_test = sent.since(stop);
        show("after Test off", &after_test);

        // Test on, then panic as the panic button does (panic.rs), and the
        // toy's sender stopping it too (toy_emitter_thread.rs)
        stroke_test(&rt, 1, device.clone(), layout, feature, 0.5, safety.clone());
        std::thread::sleep(Duration::from_secs(2));
        let panic = Instant::now();
        safety.panic();
        rt.block_on(client.stop_all_devices()).unwrap();
        rt.block_on(device.stop()).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let after_panic = sent.since(panic);
        show("after panic", &after_panic);

        // One step may already be on its way when the stop lands
        let late_test = fsetsite_after(&after_test, 0.25);
        let late_panic = fsetsite_after(&after_panic, 0.25);
        assert!(
            late_test.is_empty(),
            "still moving after Test off: {late_test:?}"
        );
        assert!(
            late_panic.is_empty(),
            "still moving after panic: {late_panic:?}"
        );
        // Mply would set the Solace Pro stroking on its own
        for (label, sent) in [("Test off", &after_test), ("panic", &after_panic)] {
            let mply: Vec<_> = sent.iter().filter(|(_, s)| s.starts_with("Mply")).collect();
            assert!(mply.is_empty(), "Mply sent after {label}: {mply:?}");
        }
    }
}
