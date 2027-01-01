# Settings files

What Hedon saves, where, and how it reads files it can't fully understand.

## Where the code is

| File | What it does |
|---|---|
| `vcore/config/app.rs` | `HedonConfig` (`Config.json`): loading, defaults, migrations |
| `vcore/config/toy.rs` | A toy's saved settings (`VCToyConfig`), offline toys |
| `vcore/config/toy_location.rs` | Where a toy's settings are kept |
| `toy_handling/toyops.rs` | Loading and saving a connected toy's settings |
| `util/settings_file.rs` | Reading files that are partly unreadable, dated backups |
| `util/renamed_folders.rs` | Moves settings from the old VibeCheck folders |
| `util/webview_data.rs` | Clears the webview's data once after certain updates |

All paths are under `src-tauri/src/`.

## The files

In the config folder (`~/.config/com.hedon` on Linux, `%APPDATA%\com.hedon`
on Windows):

- `Config.json`: the app's settings (`HedonConfig`).
- `ToyConfigs/<toy>.json`: each toy model's settings, one file per model.

Logs are elsewhere (`~/.local/share/com.hedon/logs`, or
`%LOCALAPPDATA%\com.hedon\logs`), see `util/log_file.rs`.

## App settings

`HedonConfig` is read once at startup, kept in the app state, and saved
whenever the window changes a setting (`call_plane::native_set_hedon_config`).
The window sees a copy shaped for it (`FeHedonConfig`), not the struct
itself.

Every setting takes its default when it's missing from the file, so older
files always load (`#[serde(default)]` on the struct, or a default function
on a field). When a setting is renamed, keep reading the old name with
`#[serde(alias = "...")]`, as `master_intensity` does for `master_volume`.

## Toy settings

A connected toy's settings load when it connects and save when the window
changes them. By default they're `ToyConfigs/<toy>.json`, but an app built on
Hedon can keep some toys' settings elsewhere, for example per avatar
(`Extensions::toy_settings_location`). Every load and save asks
`toy_location.rs` first, and falls back to the default file. When the answer
may have changed, `call_plane::native_reload_toy_settings` loads every toy's
settings again.

## Files that can't be read

A file from a newer build, one edited by hand, or one cut short by a crash
may hold something this build can't read. `util/settings_file.rs` reads what
it can instead of giving up on the whole file:

- a setting that can't be read goes back to its default;
- an item in a list that can't be read is left out whole, so nothing
  half-read runs;
- the file is kept as it was, as `<name>.bad-<date>-<time>`, never over an
  older backup, and the user is told what went back to its defaults;
- a file that isn't settings at all is moved to that name, and the defaults
  are written in its place.

[Errors](../runtime/errors.md#settings-files-that-cant-be-read) covers how
the user is told. Warnings found while starting are held until the window
listens for them.

## Before changing this area

- **Never make a setting required.** Give every new field a default, so files
  from older builds load.
- **Think about going back.** A user may run an older build after a newer one.
  A new field is fine (older builds ignore it), but changing a field's type
  means older builds can't read it: they'll reset that setting and keep a
  backup. Prefer a new field to a changed one.
- **Test both ways**: a file without the new setting loads, and the new
  setting survives a save and load.
