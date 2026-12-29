# buttplug_server 12.0.2, patched for Hedon

A copy of [buttplug_server](https://crates.io/crates/buttplug_server)
12.0.2 (BSD-3-Clause, see LICENSE; README left out), used through `[patch.crates-io]` in
`src-tauri/Cargo.toml`, with one change:

- `src/device/protocol_impl/thehandy_v3/mod.rs`: position commands are sent
  with `stop_on_target: true` (and its test checks for that). With it off,
  The Handy 2 keeps moving past each position at the same speed, never
  slower than its 32 mm/s minimum, until the next command, so it drifts
  once Hedon stops sending.

When updating Buttplug, copy the new version here and make the same change,
or drop this copy once Buttplug sends the flag on itself.
- `Cargo.toml`: no `readme` line, since the README isn't copied.
