# How Hedon works

Hedon turns what VRChat sends over OSC (avatar parameters, SPS and TPS
contacts) into levels for toys, and sends them to the toys through a
Buttplug server. It's a [Tauri](https://tauri.app/) app: a Rust backend in
`src-tauri/` and a React frontend in `src/`.

This page is the map. Each area has its own page below, saying where its code
is and what to know before changing it.

## The parts

| Part | Where | What it does |
|---|---|---|
| The app | `src-tauri/src/` | Settings, toys, OSC, the window's commands and events |
| The runtime | `src-tauri/crates/hedon-core/` | Graphs of modules, the signal and event planes, the safety layer |
| The frontend | `src/` | The window: toys, settings, diagnostics, themes |
| osc-tool | `src-tauri/crates/osc-tool/` | Checks OSC without VRChat |
| Buttplug | `src-tauri/vendor/buttplug_server/` | A copy of Buttplug's server with a few changes (its `HEDON.md` lists them) |

`src-tauri/src/lib.rs` is Hedon as a library: `run` starts the app, and
`main.rs` calls it with no extensions. Another app can build on the library
and add its own parts ([Extensions](./areas/extensions.md)).

## How a value travels from VRChat to a toy

1. **VRChat finds Hedon.** In OSCQuery mode Hedon advertises its OSC port,
   and VRChat sends avatar parameters there ([OSC and OSCQuery](./areas/osc.md)).
2. **The OSC input** receives each message and puts its value on the signal
   plane, at the parameter's address.
3. **Each toy's graph** reads the parameters its motors listen to. An input
   processor (SPS, TPS) turns a family of parameters into one level, then
   the motor's mode (smooth, rate, constant, or a stroker motion) shapes it.
4. **The safety layer** applies the master intensity and panic stop. No
   command reaches a toy without going through it.
5. **The toy output** sends the level to the toy through the Buttplug client
   ([Toys and Bluetooth](./areas/toys.md)).

Graphs tick at a fixed rate, so a toy gets steady updates however fast
VRChat sends. [Toy command path](./runtime/toy-command-path.md) follows a
value through every step in detail.

## Turning on and off

Hedon is off until the user (or the OSC API) turns it on. Turning on starts
a listening session: the OSC input, every toy's graph and the graph runner,
on their own async runtime. Turning off stops every toy and ends the session.
While off, a small listener still answers the OSC API, so VRChat can turn
Hedon on. [Example round trip](./ipc/enable-round-trip.md) walks through it.

## Pages

**Areas**
- [Toys and Bluetooth](./areas/toys.md): the toy service, finding toys, a
  toy's life from connecting to removed, saved toys
- [OSC and OSCQuery](./areas/osc.md): ports, OSCQuery, the avatar catalog,
  the OSC API, noticing when no data arrives
- [Settings files](./areas/settings.md): `Config.json`, toy settings, where
  they're kept, and reading files that are partly unreadable
- [The frontend](./areas/frontend.md): the window's layout, talking to the
  backend, themes
- [Extensions](./areas/extensions.md): what an app built on Hedon can add

**Runtime**
- [hedon-core](./runtime/hedon-core.md): graphs, modules, the two data
  planes, diagnostics, the safety layer
- [Writing modules](./runtime/writing-modules.md): adding an input,
  processor or output
- [Toy command path](./runtime/toy-command-path.md): an OSC message to a
  toy motor, step by step
- [Errors](./runtime/errors.md): how problems reach the user, panics, logs

**Frontend and backend**
- [Command plane](./ipc/command-plane.md): the window calling the backend
- [Emit plane](./ipc/emit-plane.md): the backend telling the window

**[How do I...](./recipes.md)** add a setting, a command, a module, a theme,
or cut a release.

## Checks

Before a pull request, from the repository root:

```bash
yarn lint:check && yarn format:check     # tsc, eslint, prettier
cd src-tauri && cargo test --workspace   # Rust tests (also writes the TS bindings)
```
