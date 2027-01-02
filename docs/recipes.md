# How do I...

Short recipes for common jobs. Paths under `src-tauri/src/` unless they say
otherwise.

## Add an app setting

Take `panel_opacity` as the example to follow.

1. **Save it.** Add the field to `HedonConfig` in `vcore/config/app.rs`, with
   its value in `impl Default for HedonConfig`. It takes its default when the
   file doesn't have it, so older files keep loading. Use a default function
   (`#[serde(default = "...")]`) if the struct's default isn't the one you
   want for older files.
2. **Show it to the window.** Add it to `FeHedonConfig` in
   `frontend/frontend_types.rs`, fill it in `native_get_hedon_config` and read
   it back, checked and kept in range, in `native_set_hedon_config`
   (`vcore/ipc/call_plane.rs`).
3. **Regenerate the types.** Run `cargo test` in `src-tauri/`, which writes
   `src-tauri/bindings/FeHedonConfig.ts`.
4. **Add the control.** On the Settings page (`src/features/Config.tsx`), add
   a `SettingsRow` (`src/components/SettingsPage.tsx`) with a short label and
   its tooltip in `TOOLTIP` (`src/data/constants.ts`). Read the value from
   `config` and save it with `saveConfig({ your_setting: value })`
   (`src/context/CoreEvents.tsx`).
5. **Test it.** A file without the setting loads with its default, and a
   saved value survives a save and load (see the tests in
   `vcore/config/app.rs`).

## Add a command the window calls

1. Write the command as a `#[tauri::command]` function, usually in
   `frontend/frontend_native.rs`, calling into `vcore/ipc/call_plane.rs` for
   anything that needs the app state.
2. Add it to the `generate_handler!` list in `lib.rs`.
3. Add its name to `INVOKE` in `src/data/constants.ts`, and call it with
   `invoke(INVOKE.YOUR_COMMAND, { ... })`.
4. Errors go back as the command's result, shown by the caller. See
   [Errors](./runtime/errors.md#command-errors).

[Command plane](./ipc/command-plane.md) has more, including `Control`, which
gives the same actions to code outside the window.

## Tell the window something from the backend

- **An event the window reacts to:** add an emit in `vcore/ipc/emit_plane.rs`
  and its name to `LISTEN` in `src/data/constants.ts`. See
  [Emit plane](./ipc/emit-plane.md).
- **A problem the user should hear about:** report it through the
  `ErrorReporter` (`reporter.warning(module, code, message)`). It's logged,
  added to diagnostics and shown as a toast, with repeats held back. See
  [Errors](./runtime/errors.md#background-problems-the-reporter).

## Add an input, processor or output

See [Writing modules](./runtime/writing-modules.md).

## Add a theme

See [src/theme/README.md](../src/theme/README.md). Every file in
`src/theme/themes/` is picked up automatically.

## Change how a toy stops or moves

Start with [Toys and Bluetooth](./areas/toys.md), and check the Buttplug copy's
`src-tauri/vendor/buttplug_server/HEDON.md` for what's already changed there.
Add a test with the fake Solace Pro (`util/fake_toy.rs`) for stop and panic
changes.

## Cut a release

1. On a branch, bump the version in `src-tauri/tauri.conf.json`,
   `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`.
2. Open a pull request named after the version, and merge it once the checks
   pass.
3. Tag the merge commit with the version (`0.11.27`, no `v`) and push the tag.
4. Run the **build** workflow on GitHub (Actions, build, Run workflow). It
   makes a draft release for the version with the Windows and Linux
   installers and the updater's `latest.json`, and fails if a platform is
   missing from it.
5. Write the release notes and publish the draft. Publishing is what makes
   the app's updater offer it.
