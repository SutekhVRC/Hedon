/*
 * OSCQuery mode: advertises Hedon so VRChat sends it OSC, and finds out
 * where VRChat listens.
 *
 * While the app runs in OSCQuery mode (not only while Hedon is on), a
 * task:
 * - advertises Hedon's OSC port over OSCQuery (mDNS + HTTP), so VRChat
 *   finds it and sends avatar parameters there;
 * - reads the port VRChat receives OSC on every few seconds, for sending
 *   battery levels (VRChat's OSCQuery service is the one the avatar catalog
 *   found, see avatar_catalog.rs).
 *
 * The UDP port itself is held by Hedon's OSC listeners (the session's
 * OSC input while on, the off-state listener while off), on every interface:
 * VRChat ignores the advertised OSC address and sends to the machine's LAN
 * address. VRChat also ignores the mDNS goodbye and keeps sending to a port
 * it has found, so the port is kept for the whole run and saved for the next
 * (OSCNetworking::oscquery_port).
 *
 * VRChat also keeps sending to its default port, 127.0.0.1:9001, whatever it
 * finds over OSCQuery. With nothing listening there, those sends fail, and
 * through Proton enough failures make VRChat stop sending OSC for the session
 * ("OSC sending failed too often"). So the task also holds 9001 while it's
 * free, and throws away what arrives: the same data arrives on Hedon's
 * own port. It only notes when VRChat's data last arrived, for noticing when
 * it doesn't arrive on Hedon's own port (data_watch.rs). If another app has 9001, it's the one listening; the task tries
 * again every few seconds in case it lets go.
 *
 * Until VRChat finds Hedon, though, the data on 9001 is all there is: late
 * in a long session VRChat can stop finding new OSCQuery services at all
 * (seen 2026-12-24 on Windows, for Hedon and OVRToolkit alike). So while
 * the session's OSC input asks for it (default_port_fallback), what arrives
 * on 9001 is passed to it, until data arrives on Hedon's own port and the
 * input lets go (hedon-core's OscInput::with_fallback).
 *
 * The user can make the task let go of 9001 (Settings > VRChat connection), so
 * another app can have it. It then stays let go until the user asks for it to
 * be held again, or Hedon restarts.
 *
 * Changes are logged to the diagnostics log under `oscquery`.
 */

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hedon_core::{Diagnostics, ModuleInstanceId};
use log::{info, warn};
use parking_lot::Mutex;
use rosc::OscPacket;
use tokio::net::UdpSocket;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use vrcoscquery::{discovery, OscQueryService};

use super::avatar_catalog::AvatarCatalog;
use super::DEFAULT_BIND;

/// The name Hedon advertises.
const SERVICE_NAME: &str = "Hedon";

/// How long reading VRChat's HOST_INFO may take.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(3);

/// How often to read where VRChat receives OSC (and notice it closing or
/// restarting).
const LOOKUP_EVERY: Duration = Duration::from_secs(10);

/// How long letting go of VRChat's default port, or holding it again, may
/// take before the answer says how it stands.
const PORT_CHANGE_WAIT: Duration = Duration::from_secs(1);
const PORT_CHANGE_POLL: Duration = Duration::from_millis(20);

/// How often data on VRChat's default port is looked at; the rest is thrown
/// away unread.
const NOTE_EVERY: Duration = Duration::from_secs(1);

/// The diagnostics log module (shared with the avatar parameter lookup).
const LOG_MODULE: &str = "oscquery";
const LOG_LABEL: &str = "OSCQuery";

/// What OSCQuery mode is doing, for the Settings page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OscQueryStatus {
    /// The OSC port being advertised, once advertising started.
    pub advertising: Option<u16>,
    /// Where VRChat receives OSC, while VRChat is found.
    pub vrchat: Option<SocketAddrV4>,
    /// Why advertising failed, if it did.
    pub error: Option<String>,
    /// Whether Hedon is holding VRChat's default port (9001), so VRChat's
    /// sends there don't fail.
    pub holding_default_port: bool,
    /// When VRChat's data last arrived on its default port, while held
    /// (noted at most once per NOTE_EVERY).
    pub default_port_data: Option<Instant>,
    /// When data on the default port was last passed to the session's OSC
    /// input, because VRChat hasn't found Hedon (noted at most once per
    /// NOTE_EVERY).
    pub default_port_passed: Option<Instant>,
}

/// Where data on VRChat's default port goes while VRChat hasn't found Hedon:
/// the session's OSC input, while it asks for it.
type Fallback = Arc<Mutex<Option<UnboundedSender<Vec<u8>>>>>;

/// Runs OSCQuery mode's task. Cheap to clone; clones share the task.
#[derive(Clone)]
pub struct OscQuery {
    status: Arc<Mutex<OscQueryStatus>>,
    task: Arc<Mutex<Option<JoinHandle<()>>>>,
    /// The user let go of VRChat's default port. Kept when the task restarts.
    let_go: Arc<watch::Sender<bool>>,
    /// Kept when the task restarts, as the session's input outlives it.
    fallback: Fallback,
}

impl Default for OscQuery {
    fn default() -> Self {
        Self {
            status: Arc::default(),
            task: Arc::default(),
            let_go: Arc::new(watch::channel(false).0),
            fallback: Fallback::default(),
        }
    }
}

impl OscQuery {
    /// Starts advertising `osc_port` (replacing anything running) on
    /// `runtime`. VRChat is looked up through `catalog`.
    pub fn start(
        &self,
        runtime: &tokio::runtime::Handle,
        osc_port: u16,
        diagnostics: Diagnostics,
        catalog: AvatarCatalog,
    ) {
        self.stop();
        let status = self.status.clone();
        let task = runtime.spawn(run(
            osc_port,
            status,
            self.let_go.subscribe(),
            self.fallback.clone(),
            diagnostics,
            catalog,
        ));
        *self.task.lock() = Some(task);
    }

    /// Stops advertising. The task's service is dropped, which sends the
    /// mDNS goodbye (VRChat ignores it, so the port stays held by the OSC
    /// listener anyway).
    pub fn stop(&self) {
        if let Some(task) = self.task.lock().take() {
            task.abort();
        }
        *self.status.lock() = OscQueryStatus::default();
    }

    pub fn status(&self) -> OscQueryStatus {
        self.status.lock().clone()
    }

    /// Whether the user let go of VRChat's default port.
    pub fn default_port_let_go(&self) -> bool {
        *self.let_go.borrow()
    }

    /// Lets go of VRChat's default port until told otherwise, or holds it
    /// again if it's free. Returns once that's done, or couldn't be done.
    pub async fn set_default_port_let_go(&self, let_go: bool) {
        self.let_go.send_replace(let_go);
        let deadline = Instant::now() + PORT_CHANGE_WAIT;
        while Instant::now() < deadline {
            let status = self.status();
            if status.advertising.is_none() || status.holding_default_port != let_go {
                return;
            }
            tokio::time::sleep(PORT_CHANGE_POLL).await;
        }
    }

    /// Where VRChat receives OSC, while it's found.
    pub fn vrchat(&self) -> Option<SocketAddrV4> {
        self.status.lock().vrchat
    }

    /// What arrives on VRChat's default port from now on, while Hedon holds
    /// it, for the session's OSC input to use until VRChat finds Hedon.
    /// Replaces the last receiver handed out; dropping it stops the passing.
    pub fn default_port_fallback(&self) -> UnboundedReceiver<Vec<u8>> {
        let (tx, rx) = unbounded_channel();
        *self.fallback.lock() = Some(tx);
        rx
    }

    /// Whether data on VRChat's default port reached the session's OSC
    /// input in the last `within`, because VRChat hasn't found Hedon.
    pub fn default_port_passed_within(&self, within: Duration) -> bool {
        let in_use = self
            .fallback
            .lock()
            .as_ref()
            .is_some_and(|tx| !tx.is_closed());
        in_use
            && self
                .status
                .lock()
                .default_port_passed
                .is_some_and(|at| at.elapsed() <= within)
    }

    /// Whether VRChat's data arrived on its default port, while Hedon
    /// holds it, in the last `within`.
    pub fn default_port_data_within(&self, within: Duration) -> bool {
        self.status
            .lock()
            .default_port_data
            .is_some_and(|at| at.elapsed() <= within)
    }
}

async fn run(
    osc_port: u16,
    status: Arc<Mutex<OscQueryStatus>>,
    let_go: watch::Receiver<bool>,
    fallback: Fallback,
    diagnostics: Diagnostics,
    catalog: AvatarCatalog,
) {
    let module = ModuleInstanceId::new(LOG_MODULE);
    let log = |message: String| diagnostics.log(&module, LOG_LABEL, move || message);

    let osc_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, osc_port);
    let _service = match OscQueryService::start(SERVICE_NAME, osc_addr).await {
        Ok(service) => {
            info!("OSCQuery: advertising Hedon on port {}", osc_port);
            log(format!(
                "Advertising Hedon: VRChat will send OSC to port {osc_port}"
            ));
            status.lock().advertising = Some(osc_port);
            service
        }
        Err(e) => {
            warn!("OSCQuery: couldn't advertise Hedon: {}", e);
            log(format!("Couldn't advertise Hedon: {e}"));
            status.lock().error = Some(e.to_string());
            return;
        }
    };

    tokio::join!(
        hold_default_port(DEFAULT_BIND, &status, let_go, &fallback, &log),
        look_for_vrchat(&catalog, &status, &log),
    );
}

/// Keeps track of where VRChat receives OSC. Never returns.
async fn look_for_vrchat(
    catalog: &AvatarCatalog,
    status: &Mutex<OscQueryStatus>,
    log: &(impl Fn(String) + Sync),
) {
    loop {
        let found = find_vrchat_osc(catalog).await;
        let previous = std::mem::replace(&mut status.lock().vrchat, found);
        if found != previous {
            match found {
                Some(addr) => {
                    info!("OSCQuery: VRChat found, receiving OSC on {}", addr);
                    log(format!("VRChat found: it receives OSC on {addr}"));
                }
                None => {
                    info!("OSCQuery: VRChat not found");
                    log("VRChat not found (not running, or OSC is off)".to_owned());
                }
            }
        }
        tokio::time::sleep(LOOKUP_EVERY).await;
    }
}

/// Holds VRChat's default port (`addr`) while it's free, unless the user let
/// go of it. Never returns while `let_go`'s sender lives.
async fn hold_default_port(
    addr: SocketAddrV4,
    status: &Mutex<OscQueryStatus>,
    mut let_go: watch::Receiver<bool>,
    fallback: &Fallback,
    log: &(impl Fn(String) + Sync),
) {
    loop {
        if *let_go.borrow_and_update() {
            if let_go.changed().await.is_err() {
                return;
            }
            continue;
        }
        let Ok(socket) = UdpSocket::bind(addr).await else {
            // Another app has it: try again later, or when asked to
            match tokio::time::timeout(LOOKUP_EVERY, let_go.changed()).await {
                Ok(Err(_)) => return,
                _ => continue,
            }
        };
        info!("OSCQuery: holding {} for VRChat's default sends", addr);
        log(format!(
            "Holding {addr} (VRChat's default port), so VRChat's sends there don't fail"
        ));
        status.lock().holding_default_port = true;

        let changed = tokio::select! {
            changed = let_go.wait_for(|let_go| *let_go) => changed.map(|_| ()),
            _ = drain(&socket, status, fallback, log) => Ok(()),
        };
        drop(socket);
        {
            let mut status = status.lock();
            status.holding_default_port = false;
            status.default_port_data = None;
            status.default_port_passed = None;
        }
        info!("OSCQuery: let go of {}", addr);
        log(format!(
            "Let go of {addr} (VRChat's default port) for other apps"
        ));
        if changed.is_err() {
            return;
        }
    }
}

/// Throws away what arrives on VRChat's default port, noting when VRChat's
/// data arrived, or passes it to `fallback` while that's taken. Starting
/// and stopping passing it on are logged. Never returns.
async fn drain(
    socket: &UdpSocket,
    status: &Mutex<OscQueryStatus>,
    fallback: &Fallback,
    log: &(impl Fn(String) + Sync),
) {
    let mut buf = [0u8; rosc::decoder::MTU];
    let mut looked: Option<Instant> = None;
    let mut passed: Option<Instant> = None;
    let mut passing = false;
    loop {
        let len = match socket.recv_from(&mut buf).await {
            Ok((len, _)) => len,
            Err(_) => {
                // Per packet, but don't spin if it keeps failing
                tokio::time::sleep(NOTE_EVERY).await;
                continue;
            }
        };
        let pass = pass_on(fallback, &buf[..len]);
        match pass {
            Pass::Passed if !passing => {
                passing = true;
                info!("OSCQuery: VRChat hasn't found Hedon, using its data on port 9001");
                log(
                    "VRChat hasn't found Hedon yet: using VRChat's data on port 9001 until it does"
                        .to_owned(),
                );
            }
            Pass::Stopped if passing => {
                passing = false;
                info!("OSCQuery: stopped using VRChat's data on port 9001");
                log("Stopped using VRChat's data on port 9001: VRChat found Hedon, or Hedon was turned off".to_owned());
            }
            _ => {}
        }
        if pass == Pass::Passed && !passed.is_some_and(|at| at.elapsed() < NOTE_EVERY) {
            passed = Some(Instant::now());
            status.lock().default_port_passed = passed;
        }
        if looked.is_some_and(|at| at.elapsed() < NOTE_EVERY) {
            continue;
        }
        if is_avatar_data(&buf[..len]) {
            looked = Some(Instant::now());
            status.lock().default_port_data = looked;
        }
    }
}

/// What [`pass_on`] did with a packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Nothing asks for the default port's data.
    Unwanted,
    Passed,
    /// The session's OSC input let go: VRChat found Hedon, or the session
    /// ended.
    Stopped,
}

/// Passes `packet` to the session's OSC input, if it still wants it.
fn pass_on(fallback: &Fallback, packet: &[u8]) -> Pass {
    let mut fallback = fallback.lock();
    let Some(tx) = fallback.as_ref() else {
        return Pass::Unwanted;
    };
    if tx.send(packet.to_vec()).is_ok() {
        return Pass::Passed;
    }
    *fallback = None;
    Pass::Stopped
}

/// Whether a packet is what VRChat sends about the avatar.
fn is_avatar_data(packet: &[u8]) -> bool {
    fn any(packet: &OscPacket) -> bool {
        match packet {
            OscPacket::Message(msg) => msg.addr.starts_with("/avatar/"),
            OscPacket::Bundle(bundle) => bundle.content.iter().any(any),
        }
    }
    rosc::decoder::decode_udp(packet).is_ok_and(|(_, packet)| any(&packet))
}

/// Where VRChat receives OSC, from its OSCQuery `HOST_INFO`. VRChat's
/// server is the one the avatar catalog found, so it isn't looked up twice.
async fn find_vrchat_osc(catalog: &AvatarCatalog) -> Option<SocketAddrV4> {
    let vrchat = catalog.vrchat()?;
    let info = discovery::host_info(&vrchat, LOOKUP_TIMEOUT).await.ok()?;
    // VRChat advertises 127.0.0.1 for itself; fall back to the address it
    // was found on if OSC_IP isn't a usable IPv4 address
    let ip = info
        .osc_ip
        .parse::<Ipv4Addr>()
        .ok()
        .filter(|ip| !ip.is_unspecified())
        .or(match vrchat.addr {
            SocketAddr::V4(addr) => Some(*addr.ip()),
            SocketAddr::V6(_) => None,
        })?;
    Some(SocketAddrV4::new(ip, info.osc_port))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosc::{encoder, OscMessage, OscType};

    fn packet(addr: &str) -> Vec<u8> {
        encoder::encode(&OscPacket::Message(OscMessage {
            addr: addr.into(),
            args: vec![OscType::Float(0.5)],
        }))
        .unwrap()
    }

    #[test]
    fn only_avatar_messages_count_as_vrchats_data() {
        assert!(is_avatar_data(&packet("/avatar/parameters/Voice")));
        assert!(!is_avatar_data(&packet("/tracking/head")));
        assert!(!is_avatar_data(b"not osc"));
    }

    #[tokio::test]
    async fn draining_notes_when_vrchats_data_arrives() {
        let held = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = held.local_addr().unwrap();
        let query = OscQuery::default();
        assert!(!query.default_port_data_within(Duration::from_secs(60)));

        let (status, fallback) = (query.status.clone(), query.fallback.clone());
        let task = tokio::spawn(async move { drain(&held, &status, &fallback, &|_| {}).await });
        let sender = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let voice = packet("/avatar/parameters/Voice");
        let noted = async {
            while !query.default_port_data_within(Duration::from_secs(60)) {
                sender.send_to(&voice, addr).await.unwrap();
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(2), noted)
            .await
            .unwrap();
        task.abort();
    }

    #[tokio::test]
    async fn the_default_port_is_passed_on_while_asked_for() {
        let held = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = held.local_addr().unwrap();
        let query = OscQuery::default();
        let (status, fallback) = (query.status.clone(), query.fallback.clone());
        let logged = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = logged.clone();
        let task =
            tokio::spawn(
                async move { drain(&held, &status, &fallback, &|m| log.lock().push(m)).await },
            );
        let sender = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let voice = packet("/avatar/parameters/Voice");
        let wait = Duration::from_secs(2);

        let mut rx = query.default_port_fallback();
        sender.send_to(&voice, addr).await.unwrap();
        let got = tokio::time::timeout(wait, rx.recv()).await.unwrap();
        assert_eq!(got, Some(voice.clone()));
        assert!(query.default_port_passed_within(Duration::from_secs(60)));

        // The input let go (VRChat found Hedon): no longer passed on
        drop(rx);
        assert!(!query.default_port_passed_within(Duration::from_secs(60)));
        sender.send_to(&voice, addr).await.unwrap();
        let cleared = async {
            while query.fallback.lock().is_some() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(wait, cleared).await.unwrap();
        task.abort();
        let logged = logged.lock().clone();
        assert_eq!(logged.len(), 2, "{logged:?}");
        assert!(logged[0].starts_with("VRChat hasn't found Hedon yet"));
        assert!(logged[1].starts_with("Stopped using VRChat's data on port 9001"));
    }

    #[tokio::test]
    async fn the_default_port_is_let_go_and_held_again() {
        let free = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let SocketAddr::V4(addr) = free.local_addr().unwrap() else {
            panic!("bound to IPv4");
        };
        drop(free);

        let query = OscQuery::default();
        query.status.lock().advertising = Some(1);
        let (status, let_go) = (query.status.clone(), query.let_go.subscribe());
        let task = tokio::spawn(async move {
            hold_default_port(addr, &status, let_go, &Fallback::default(), &|_| {}).await;
        });

        query.set_default_port_let_go(false).await;
        assert!(query.status().holding_default_port);
        assert!(UdpSocket::bind(addr).await.is_err(), "held");

        query.set_default_port_let_go(true).await;
        assert!(!query.status().holding_default_port);
        let other_app = UdpSocket::bind(addr).await.expect("let go");

        // Another app has it: not held, but tried again when asked
        query.set_default_port_let_go(false).await;
        assert!(!query.status().holding_default_port);
        drop(other_app);
        query.set_default_port_let_go(false).await;
        assert!(query.status().holding_default_port);

        task.abort();
    }

    #[test]
    fn letting_go_outlasts_the_task() {
        let query = OscQuery::default();
        assert!(!query.default_port_let_go());
        query.let_go.send_replace(true);
        query.stop();
        assert!(query.default_port_let_go());
        assert!(query.clone().default_port_let_go());
    }
}
