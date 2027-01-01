# Toys and Bluetooth

How Hedon reaches toys, finds them, and keeps track of them from the moment
they connect until they're gone. What happens to a level on its way to a toy
is in [Toy command path](../runtime/toy-command-path.md).

## Where the code is

| File | What it does |
|---|---|
| `util/toy_service.rs` | The Buttplug connection: Hedon's own server, or Intiface Central |
| `util/bluetooth.rs` | The local server's Bluetooth and Lovense dongle setup |
| `util/bluez.rs` | Linux: clears BlueZ's leftover toy entries before a scan |
| `vcore/scan.rs` | Scans that stop themselves after the scan length |
| `toy_handling/runtime/client_event_handler.rs` | Buttplug's events: a toy added or removed, the server gone |
| `toy_handling/runtime/toy_management_handler.rs` | The listening session: starts and stops each toy's graph and output |
| `toy_handling/toy_manager.rs` | Online toys, and saved toys' settings |
| `toy_handling/toyops.rs` | A toy (`VCToy`), its motors and its settings |
| `toy_handling/runtime/toy_output.rs` | Toy module names and the Buttplug output |
| `util/fake_toy.rs` | A fake Lovense Solace Pro for tests |

All paths are under `src-tauri/src/`.

## The toy service

Toys are reached through a Buttplug server (`util/toy_service.rs`):

- **Local**, the default: Hedon's own server, in the same process, using this
  computer's Bluetooth and the Lovense USB dongle.
- **Intiface**: Intiface Central, on the desktop or the phone app, over a
  websocket. For computers without Bluetooth.

Everything after the connection only uses the `ButtplugClient` in the app
state, so scanning, outputs, battery and saved toys work the same either way.
`toy_service::run` supervises the connection for the whole run: when it drops
(Intiface closed, the phone asleep), Buttplug removes every toy, the user is
told once, and it tries again every few seconds. Changing the setting
disconnects the old client and connects the new one straight away.

Hedon uses a copy of Buttplug's server (`src-tauri/vendor/buttplug_server`,
through `[patch.crates-io]`) with a few changes of its own, such as how The
Handy 2 and the Lovense Solace Pro stop. Its `HEDON.md` lists every change.
Read it before updating Buttplug, so none get lost.

## Finding toys

A scan asks Buttplug to look for toys. `vcore/scan.rs` owns the timer that
stops it after `scan_length` seconds, whether the scan came from the button
or from **Scan on disconnect**, and tells the window when it stops. Each start
and stop bumps a generation number, so an old timer never cuts a new scan
short.

On Linux, a toy turned off without disconnecting stays on BlueZ's device
list, and scans can't find it again for a while. `util/bluez.rs` clears
unused entries before each scan, leaving paired devices such as headphones
alone.

## A toy's life

1. **Added.** Buttplug reports `DeviceAdded`. The client event handler makes a
   `VCToy`, loads its saved settings (or makes defaults the first time), and
   sends it to the toy management handler. Its battery is read a few seconds
   later, as some toys don't answer straight away.
2. **Running.** While Hedon is on, the toy management handler builds the
   toy's graph from its settings (`toy_graph.rs`) and starts its emitter task,
   which sends its motors' levels at the toy's update rate.
3. **Changed.** A settings change from the window rebuilds the toy's graph
   and saves its settings.
4. **Removed.** Buttplug reports `DeviceRemoved` (turned off, out of range,
   or the server gone). Its graph and output stop, and it leaves the online
   list. Its settings stay saved, so it shows as an offline toy.

A toy's module id, like `toy:lovense_lush:0`, comes from its name and motor,
not Buttplug's device index, so it stays the same across reconnects.

## Saved toys

Each toy model's settings are saved as `ToyConfigs/<toy>.json` in the config
folder. The toy manager loads them all at startup, so offline toys show in
the window. An app built on Hedon can keep them somewhere else, for example
per avatar ([Settings files](./settings.md#toy-settings)).

## Strokers

A toy with a position output (The Handy 2, the Lovense Solace Pro) gets a
stroker page instead of motor modes. Its motions (Follow, Rhythm, Stroke) are
in hedon-core's `modules/stroker.rs`. They send whole moves with a duration
instead of every change, and hold still once a move is over.

## Before changing this area

- **Test with real toys** when changing connection or stop behaviour. Toys
  differ: some keep moving until told otherwise, some ignore repeats.
- **The fake Solace Pro** (`util/fake_toy.rs`) runs Hedon's real Test and
  panic through the real Buttplug server and Lovense code, and records every
  message the "toy" gets. Add a test there for stop or panic changes.
- **Don't keep Buttplug device indexes** past a toy's removal: a reconnected
  toy can get a different one.
