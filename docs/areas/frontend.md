# The frontend

The window: a React app in `src/`, built with Vite, styled with Tailwind,
talking to the Rust backend through Tauri.

## Where the code is

| Folder | What's in it |
|---|---|
| `main.tsx`, `boot.tsx` | Start-up: load the extensions, then render the app and its providers |
| `App.tsx` | The layout: sidebar, the selected page, the status bar |
| `features/` | The pages and big pieces: toys, a toy's settings, Settings, Diagnostics, the tour |
| `components/` | Shared pieces: page headers, the Settings page's rows (`SettingsPage.tsx`), status marks, the window bar |
| `components/ui/` | Low-level UI built on Radix (dialogs, popovers, the toaster) |
| `layout/` | Buttons, sliders, switches, selects, tooltips: the app's own controls |
| `context/` | `CoreEvents` (config, toys, state and errors from the backend) and `AvatarCatalog` |
| `hooks/` | Toys, live values, diagnostics, updates |
| `theme/` | Themes and the theme provider ([theme/README.md](../../src/theme/README.md)) |
| `extensions/` | The slots an app built on Hedon fills ([Extensions](./extensions.md)) |
| `data/constants.ts` | Every command and event name, and every tooltip's text |

Types shared with the backend are generated from Rust by ts-rs into
`src-tauri/bindings/`, imported as `@bindings/...`. Running the Rust tests
(`cargo test`) writes them again after a backend type changes.

## Talking to the backend

- **Commands** go from the window to the backend with `invoke`, by the names
  in `data/constants.ts` (`INVOKE`). See [Command plane](../ipc/command-plane.md).
- **Events** come from the backend with `listen`, by the names in `LISTEN`.
  `context/CoreEvents.tsx` listens for most of them and keeps the config,
  toys and running state for the rest of the app. See
  [Emit plane](../ipc/emit-plane.md).
- **Problems** the backend reports show as toasts (`CoreEvents.tsx`). Ones
  found while starting are fetched once the window listens
  (`take_startup_notices`).

## Settings

Settings come from `CoreEvents`' `config` and are saved with its
`saveConfig`, which sends the whole config back to the backend. A page
only needs to say which field changed.

## Look and feel

- **Themes** set every colour. Use the theme's colour classes, never fixed
  colours, so every theme works.
- **Buttons** are flat raised keys, like the status bar's (`layout/Button.tsx`).
- **Text isn't selectable**, except what you type, code and logs, as in a
  desktop app (`index.css`).
- **Copy is short.** Tooltips and abouts say what something does in a
  sentence. Longer explanations go in the guide on the website.

## Before changing this area

- Run `yarn lint:check` (tsc and eslint) and `yarn format:check` (prettier).
- Check the change in every kind of theme: light, dark and see-through
  panels.
- New text the user reads should match the guide's wording for the same
  thing.
