# buttplug_server 12.0.2, patched for Hedon

A copy of [buttplug_server](https://crates.io/crates/buttplug_server)
12.0.2 (BSD-3-Clause, see LICENSE; README left out), used through `[patch.crates-io]` in
`src-tauri/Cargo.toml`, with these changes:

- `src/device/protocol_impl/thehandy_v3/mod.rs`: position commands are sent
  with `stop_on_target: true` (and its test checks for that). With it off,
  The Handy 2 keeps moving past each position at the same speed, never
  slower than its 32 mm/s minimum, until the next command, so it drifts
  once Hedon stops sending.
- `src/device/protocol_impl/lovense/`: the Lovense Solace Pro's stop sends
  nothing to the toy (`StrokerStop::Hold`). It stops as soon as the
  position updates stop, and `Mply:0:20;` or `Mply:0:0;` set it stroking
  on its own, which left it moving after a stop or panic. And a stop holds the
  position updater where it last sent the toy, in one lock with the goal,
  so a stop arriving mid-step can't send it back towards an older goal.
- `Cargo.toml`: no `readme` line, since the README isn't copied.

When updating Buttplug, copy the new version here and make the same
changes, or drop each once Buttplug does it itself.
