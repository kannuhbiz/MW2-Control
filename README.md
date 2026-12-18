# MW2 Control 2.1.2 · Modern Warfare 2 (2009) FPS unlocker, FOV changer and server browser

**[Download for Windows x64](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.2/MW2-Control-v2.1.2-win-x64.zip)** · [Release notes and checksums](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.2) · [Feature guide](docs/FEATURES.md) · [Report a bug](https://github.com/kannuhbiz/MW2-Control/issues/new)

MW2 Control is a free, open-source Windows app for **Call of Duty® Modern Warfare® 2 (2009) Multiplayer on Steam**. Find a US lobby, save an FPS and field-of-view profile, show numeric ping, and play in a borderless window. The app uses a lightweight Rust tray watcher. Closing the settings window releases the interface while the watcher stays ready.

> [!IMPORTANT]
> The executable is unsigned. Windows startup and live display changes default to **on** for new installs. You can turn either off immediately in **Settings**. Live mode changes settings in the running game and can carry anti-cheat risk. Review [Valve’s VAC guidance](https://help.steampowered.com/en/faqs/view/571A-97DA-70E9-FF74) and the rules of the server you play on.

## Quick start

1. Close MW2 and save your changes. Exit the previous C# watcher if it is running.
2. Download the **win-x64 ZIP** above or use the [direct website download](https://mw2.gtafpv.com/mw2-control/). Compare the ZIP’s SHA-256 with the checksum file on the release page.
3. Extract the ZIP and run **MW2Control.exe** once. It installs for your Windows account and adds a Start menu shortcut. You do not need administrator rights or a separate .NET installation.
4. Check **Settings**, then choose **Performance** for a profile or **Servers** to browse lobbies. Select **Save profile** to keep changes. To close the panel, use **X**. To quit the entire app, right-click the tray icon and choose **Exit**.

## FPS, FOV and ping

![MW2 Control 2.0 showing the compact Performance tab with the 333 FPS preset](docs/rust-performance.png)

The 144, 240 and 333 presets set a frame cap. The rate your PC achieves can vary. Choose **HUD & ping → Numbers** to see the game's numeric ping on the scoreboard. For a transparent FPS counter, set **Overlay → Background opacity** to zero. Use **Borderless** or **Windowed** mode and press **Ctrl + Shift + F8** to toggle the overlay.

## MW2 US Dedi servers

![MW2 Control 2.0 server browser with sample player counts, game modes and Steam join buttons](docs/servers.png)

**Join** opens a specific lobby through Steam. **Quick Join** finds a busy Mix lobby with room. FFA has its own button. The list refreshes while the Servers tab has focus and rechecks availability before handing off to Steam. You can browse with live display changes disabled. Screenshots show sample data.

## What you can change

| Area | Controls |
| --- | --- |
| Servers | Five MW2 US Dedi lobbies, player counts, maps, modes, open seats and Steam Quick Join |
| Performance | Frame cap from 60 to 500 FPS, FOV, scale, minimum FOV, and a shortcut to match the saved refresh rate |
| Overlay | Measured FPS, 1% low where Windows allows frame timing, frame time, ping, jitter, two graphs and an FPS-only view |
| HUD & ping | **Auto / Bars / Numbers**, bar count and interval, network graph, FPS counter, crosshair, teammate names, damage direction, hints and safe area |
| Visuals | Glow, distortion, depth of field, fog, film effects, lighting, reflections, impact marks, casings and texture detail |
| Game settings | Fullscreen, Borderless and Windowed modes, 16 other saved options, and recognized keyboard and mouse bindings |
| Profiles | Four starter presets, up to eight named copies, JSON import/export, reset and per-setting release |
| Console | Search the local catalog, inspect reference values, and edit supported display variables using typed commands |
| Desktop | English and French, dark/light/system themes, notifications, tray controls and local activity history |

![HUD and ping settings with Auto, Bars and Numbers choices](docs/hud.png)

## Compatibility and updates

Use Windows 10 or 11 x64 and the original Steam Multiplayer client, app 10190. Live display controls are limited to Steam build 25374019. The settings panel requires OpenGL. Run Multiplayer once to generate the game config before editing saved options.

On version 2.1.0 or newer, choose **Settings → Check for updates → Install**. If MW2 is running, save your changes and close the game and the settings window when you’re ready. On older versions, close MW2 and run the new executable. Your saved profiles and previous startup choice are retained. See [installation and removal](rust/README.md#install-and-update) for details.

## Build from source

The client lives in [rust/](rust/). Use a recent Rust MSVC toolchain and the Windows SDK. Build and test from that directory.

```powershell
Set-Location rust
cargo build --release --locked
cargo test --release --locked
```

The packaged build uses `python -I -B package.py` with Python 3.11 or later after dependencies are cached. It remaps local compiler paths and checks distributable files for machine-specific paths. [Build details](rust/README.md#build-and-verify) · [Previous C# version](https://github.com/kannuhbiz/MW2-Control/tree/v1.4.0)

## Privacy and credits

Profiles and recent activity stay on your PC. The Servers tab fetches a [public status file](https://mw2.gtafpv.com/api/status.json) over HTTPS while the tab has focus. The server receives ordinary connection information such as your IP address. MW2 Control sends no profiles, player IDs, cookies or game data in that request. The settings window asks GitHub for the newest release when it opens and when you choose **Check for updates**. GitHub receives the same ordinary connection information and the app version. **Settings → Automatic update check** turns the first one off. Steam handles joining. No website login is needed. Do not attach personal configuration files, backups or private logs to public issues.

The original code is released under the [MIT License](LICENSE). [Lindra Market](https://github.com/PierroD/Market) was a feature reference. [Anders Blomqvist’s MW2 FPS Unlocker](https://github.com/andersblomqvist/mw2-fps-unlocker) provided a cross-check for FPS and FOV compatibility. Its [MIT notice](NOTICE.txt) is included. The game, its trademarks and its assets belong to their respective owners.
