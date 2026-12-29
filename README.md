<p align="center">
  <img src="./docs/HedonBanner.png" alt="Hedon" width="100%" />
</p>

<p align="center">
  <b>Connect Bluetooth sex toys to your VRChat avatar using VRChat's OSC.</b>
</p>

> **Hedon was called VibeCheck** until 0.9.0. Your settings move across by
> themselves the first time Hedon starts. Avatars that use the app's own
> parameters (`/avatar/parameters/vibecheck/...`) need them renamed to
> `/avatar/parameters/hedon/...`.

<p align="center">
  <a href="https://github.com/SutekhVRC/Hedon/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/SutekhVRC/Hedon?style=for-the-badge&color=pink&label=release" /></a>
  <a href="https://github.com/SutekhVRC/Hedon/releases/latest"><img alt="Total downloads" src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FSutekhVRC%2FHedon%2Fbadges%2Fdownloads.json&style=for-the-badge&color=pink" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/github/license/SutekhVRC/Hedon?style=for-the-badge&color=pink" /></a>
</p>

<p align="center">
  <a href="https://github.com/SutekhVRC/Hedon/releases/latest"><b>Download</b></a>
  &nbsp;·&nbsp;
  <a href="https://hedon.sutekh.gay/guide/"><b>Guide</b></a>
  &nbsp;·&nbsp;
  <a href="https://discord.gg/nuBFFd6abF"><b>Discord</b></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/SutekhVRC/Hedon/issues"><b>Report a bug</b></a>
</p>

<p align="center">
  <img src="./docs/images/app-0.11.12.gif" alt="Looking for toys, opening a toy, picking SPS, opening its settings, and changing the theme" width="820" />
</p>

<p align="center">
  <b>Avatar gets touched</b> &nbsp;→&nbsp; <b>VRChat sends it over OSC</b> &nbsp;→&nbsp; <b>Hedon</b> &nbsp;→&nbsp; <b>your toy reacts</b>
</p>

---

## Why Hedon

- **Nothing in between, so lower latency.** [Buttplug.io](https://buttplug.io/) is built in: Hedon talks to your toys over Bluetooth itself, so every command goes straight to the toy instead of through another app, and there's nothing extra to start. Works with [hundreds of toys](https://iostindex.com/?filter0ButtplugSupport=4).
- **Intiface Central works too.** Prefer it, or no Bluetooth on your PC? Connect through [Intiface Central](https://hedon.sutekh.gay/guide/intiface-central/) on your computer or phone instead.
- **SPS and TPS built in.** SPS 3, older SPS (even mixed) and TPS, with depth, touch and frot. Or drive toys from any avatar parameter you like.
- **Easy to set up.** It finds VRChat by itself (alongside your other OSC apps), a short tour shows you around, a checklist walks you through your first toy, and it suggests your avatar's own parameters as you type, warning you if one doesn't exist. A Test button and live diagnostics show what's happening without guesswork.
- **Safe by design.** A panic stop that is always one press away (button, **Ctrl + Alt + P**, tray or avatar menu) and a master intensity for every toy.
- **Windows and Linux,** with in-app updates on both.

## Getting started

1. **Get a toy** that [Buttplug.io supports](https://iostindex.com/?filter0ButtplugSupport=4) (see [Supported toys](https://hedon.sutekh.gay/guide/supported-toys/)) and [connect it](https://hedon.sutekh.gay/guide/connecting-toys/).
2. **Install Hedon** from the [latest release](https://github.com/SutekhVRC/Hedon/releases/latest): the installer on Windows, or the AppImage, `.deb` or `.rpm` on Linux.
3. **Set up your avatar** with SPS, TPS or your own contacts: [Avatar Setup](https://hedon.sutekh.gay/guide/avatar-setup/).
4. **Turn Hedon on and look for toys.** The [App Setup](https://hedon.sutekh.gay/guide/app-setup/) guide walks you through the rest.

## Features

<p align="center">
  <img src="./docs/images/app-0.11.12.png" alt="A toy's page in Hedon, with its settings and input" width="720" />
</p>

- **Per-motor tuning:** output range, idle speed, flip input, and Smooth, Rate and Constant modes. Rate follows how fast you stroke.
- **Input filters** choose which sockets or plugs drive each toy.
- **In-game control** with the [OSC API](https://hedon.sutekh.gay/guide/osc-api/): turn Hedon on or off, panic stop, and switch toys by anatomy from your avatar menu.
- **Battery levels** sent back to VRChat for your avatar to show.
- **Live diagnostics:** see every parameter VRChat sends and what each toy makes of it, without a separate OSC tool.
- **Themes,** a tray menu with live status, scanning again when a toy drops, and desktop notifications.

<p align="center">
  <img src="./docs/images/themes-0.11.12.png" alt="Hedon's nine themes" width="560" />
</p>

## Documentation

Every guide is on [Hedon's website](https://hedon.sutekh.gay/guide/).

| Guide | What it covers |
|---|---|
| [App setup](https://hedon.sutekh.gay/guide/app-setup/) | A tour of the app and first-time setup |
| [Supported toys](https://hedon.sutekh.gay/guide/supported-toys/) | Which toys work: strokers, Lovense and other brands |
| [Connecting toys](https://hedon.sutekh.gay/guide/connecting-toys/) | Bluetooth requirements, finding toys and common Bluetooth issues |
| [Intiface Central](https://hedon.sutekh.gay/guide/intiface-central/) | Using Intiface Central (desktop or phone) instead of this computer's Bluetooth |
| [Avatar setup](https://hedon.sutekh.gay/guide/avatar-setup/) | OSC, custom setups, SPS and TPS |
| [Toy options](https://hedon.sutekh.gay/guide/toy-options/) | Every per-toy and per-motor setting |
| [Strokers](https://hedon.sutekh.gay/guide/strokers/) | The Handy, the Lovense Solace Pro and other strokers |
| [Settings](https://hedon.sutekh.gay/guide/settings/) | Every app setting |
| [OSC API](https://hedon.sutekh.gay/guide/osc-api/) | Parameters to control Hedon from inside VRChat |
| [Panic stop](https://hedon.sutekh.gay/guide/panic-stop/) | Stopping every toy at once |
| [Themes](https://hedon.sutekh.gay/guide/themes/) | The app's themes |
| [Diagnostics](https://hedon.sutekh.gay/guide/diagnostics/) | Checking what VRChat sends and what your toys make of it |
| [FAQ](https://hedon.sutekh.gay/guide/faq/) | App, connection and avatar configuration issues |

## Community

<p align="center">
  <a href="https://discord.gg/nuBFFd6abF">
    <img alt="Join the Hedon Discord" src="https://img.shields.io/badge/Discord-Join%20the%20community-5865F2?style=for-the-badge&logo=discord&logoColor=white" height="40" />
  </a>
  &nbsp;
  <a href="https://vrc.group/HEDON.9503">
    <img alt="Hedon VRChat group" src="https://img.shields.io/badge/VRChat-Hedon%20group-1C1C1C?style=for-the-badge&logo=vrchat&logoColor=white" height="40" />
  </a>
</p>

<p align="center">
  Get help, share avatar setups, suggest features and hang out.
</p>

Found a bug or have an idea? [Open an issue](https://github.com/SutekhVRC/Hedon/issues) or tell us on [Discord](https://discord.gg/nuBFFd6abF).

## Contributing

Hedon is a [Tauri](https://tauri.app/) app with a Rust backend and a React frontend. [CONTRIBUTING.md](./CONTRIBUTING.md) covers building from source, the code layout and testing without VRChat.

## License

Hedon is licensed under the [Apache License 2.0](./LICENSE).
