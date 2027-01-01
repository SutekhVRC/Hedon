# Extensions

Hedon is also a library. Another app can depend on it, run it with its own
Tauri context and frontend, and add its own parts. The Hedon app itself
(`src-tauri/src/main.rs`) runs it with none.

## Where the code is

| File | What it does |
|---|---|
| `src-tauri/src/extensions.rs` | `Extensions`: what the backend takes |
| `src-tauri/src/lib.rs` | `run`, and `embed`: what an app built on Hedon can use |
| `src-tauri/src/control.rs` | `Control`: the window's actions, for code outside the window |
| `src/extensions/types.ts` | `AppExtensions`: the frontend's slots |
| `src/extensions/index.ts` | Loads the extension module at start-up |
| `vite.config.ts` | Points `@extensions` at the app's module (`HEDON_EXTENSIONS`) |

## The backend

`hedon_lib::run(context, extensions)` starts Hedon with an app's own Tauri
context. `Extensions` can add:

- **Commands**, next to Hedon's own, with their names (Tauri takes only one
  command handler, so calls are routed by name). One with the same name as
  Hedon's replaces it.
- **Anything on the Tauri builder**: plugins, managed state.
- **Work to start once Hedon runs**, and its own tray icon.
- **Graphs and outputs in every listening session**: each time Hedon turns
  on, a `SessionExtension` gets the session's signal and event planes, the
  safety layer and a way to add graphs to the graph runner. Its `stop` runs
  just before the session ends.
- **Where toys' settings are kept**, for example per avatar
  ([Settings files](./settings.md#toy-settings)).
- **A fallback frontend**, for an app that starts without what its full
  frontend needs.

`embed` re-exports what such an app needs: `Control`, session types, toy
and motor types, toy module and port names, and the settings file reader.

## The frontend

An app's frontend module is chosen at build time: the `HEDON_EXTENSIONS`
environment variable points `@extensions` at it (`vite.config.ts`), and its
default export is an `AppExtensions`. The Hedon app uses `none.ts`, which
adds nothing. The slots include:

- pages, in the tools row or as devices under the toys;
- status bar icons, Settings sections and lines in Settings > About;
- more parts of a toy page and a motor's settings;
- more stops on the first-start tour;
- a gate shown before the app (for example terms to agree to);
- a badge and colour for the wordmark.

`types.ts` documents each slot.

## Before changing this area

- **Adding a slot is fine; changing one breaks apps built on Hedon.** Add a
  new optional field rather than changing an existing one.
- **Keep Hedon working with no extensions.** Everything an extension adds is
  optional, and the Hedon app must behave the same without it.
- Public code and docs describe extensions in general terms, never a
  particular app built on them.
