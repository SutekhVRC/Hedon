# OSC and OSCQuery

How VRChat's data reaches Hedon, how Hedon finds VRChat, and how Hedon talks
back. What happens to a parameter once it arrives is in
[Toy command path](../runtime/toy-command-path.md).

## Where the code is

| File | What it does |
|---|---|
| `osc/mod.rs` | `OSCNetworking`: the ports, automatic (OSCQuery) or set by hand |
| `osc/oscquery.rs` | Advertises Hedon over OSCQuery, finds where VRChat listens, holds port 9001 |
| `osc/avatar_catalog.rs` | The current avatar's parameters, from VRChat's OSCQuery server |
| `osc/avatar_query.rs` | The avatar's current values when Hedon starts |
| `osc/data_watch.rs` | Notices when VRChat runs but no data reaches Hedon |
| `osc/sps_switch.rs` | Turns on newer SPS avatars' haptics while Hedon needs them |
| `osc_api/mod.rs` | The OSC API: parameters that control Hedon from VRChat |
| `toy_handling/runtime/osc_routing.rs` | OSC messages that aren't avatar values, and connection events |
| `util/vrchat_osc.rs` | Finds and clears VRChat's saved avatar OSC configs |

All paths are under `src-tauri/src/`. The OSC input module itself is in
hedon-core (`modules/osc.rs`).

## Ports

VRChat sends to port 9001 and listens on 9000 unless told otherwise.

- **Automatic** (OSCQuery), the default: Hedon picks its own port, advertises
  it, and finds VRChat's listening port over OSCQuery. The port is saved
  (`OSCNetworking::oscquery_port`) and kept for the next run, because VRChat
  keeps sending to a port it has found.
- **Set by hand**: the user picks the addresses, for setups where OSCQuery
  can't work.

## OSCQuery

While the app runs in automatic mode, a task in `osc/oscquery.rs` advertises
Hedon's OSC port (mDNS and HTTP) and reads VRChat's listening port every few
seconds. The top of that file explains the details that are easy to get
wrong:

- VRChat ignores the advertised address and sends to the machine's LAN
  address, so Hedon listens on every interface.
- VRChat also keeps sending to 127.0.0.1:9001 whatever it finds. Failed sends
  there can make VRChat stop sending OSC for the rest of the session on
  Proton, so Hedon holds 9001 while it's free and throws that data away.
- Late in a long session VRChat can stop finding new OSCQuery services. Until
  it finds Hedon, the data on 9001 is passed to the session instead.
- The user can let go of 9001 in Settings, so another app can have it.

Never advertise real OSCQuery services from tests: VRChat on the same network
would find them.

## The avatar catalog

`osc/avatar_catalog.rs` reads the current avatar's parameters from VRChat's
OSCQuery server: their names, types and values. The window uses it for
parameter pickers and the avatar status, `osc/sps_switch.rs` uses it to find
a newer SPS avatar's haptics toggle, and the avatar it names decides where
toy settings come from when an app keeps them per avatar. It's read again
when the avatar changes. `osc/avatar_query.rs` fills in
current values at startup, since VRChat only sends a parameter when it
changes.

## The OSC API

Parameters under `/avatar/parameters/hedon/api/...` control Hedon from inside
VRChat: turning it on and off, and changing toys by anatomy. They work while
Hedon is off too, through a small listener, so an avatar can turn Hedon on.
The user-facing list is the [OSC API guide](https://hedon.sutekh.gay/guide/osc-api/).
Hedon also sends each toy's battery level back to VRChat.

## When no data arrives

OSCQuery can look fine while nothing reaches Hedon's port. `osc/data_watch.rs`
looks for signs that VRChat has something to send (avatar messages on 9001,
or values that change as people move and talk), and after a few signs with
nothing received, the window shows a warning. VRChat only sends a parameter
when it changes, so silence alone proves nothing.

## Testing without VRChat

[osc-tool](../../src-tauri/crates/osc-tool/README.md) sends parameters to
Hedon, sweeps them, listens for VRChat, and saves an avatar's parameters.

## Before changing this area

- **Test on Windows and on Linux (Proton).** VRChat's OSC behaves differently
  through Proton, especially around port 9001.
- **Keep a found port.** Changing Hedon's port while VRChat runs means VRChat
  keeps sending to the old one.
- Changes are logged to the diagnostics log under `oscquery`, which helps
  with reports.
