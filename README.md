# MW2 Control · Modern Warfare 2 (2009) server browser, FPS unlocker and FOV changer

**Free, open-source Windows companion for Call of Duty® Modern Warfare® 2 (2009) Multiplayer on Steam.**

[Stable Windows download](https://github.com/kannuhbiz/MW2-Control/releases/latest) · [Rust Alpha 4 prerelease](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.0.0-alpha.4) · [Feature guide](docs/FEATURES.md) · [Release notes](CHANGELOG.md) · [Report a bug](https://github.com/kannuhbiz/MW2-Control/issues/new)

Find US lobbies, join through Steam, set an FPS cap and change your field of view. MW2 Control also supports borderless windows, numeric scoreboard ping, a performance overlay, key bindings and saved audio, mouse and graphics settings.

## Try the Rust preview

[MW2 Control 2.0 Alpha 4](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.0.0-alpha.4) has a small tray watcher and a separate settings window. Closing the panel releases the interface. To quit completely, right-click the tray icon and choose **Exit**. The Servers tab refreshes only while focused.

> [!IMPORTANT]
> Alpha 4 installs per user on first launch. Windows startup and live display changes default to **on** for new installations. Review both switches in **Settings** before playing. Third-party game tools can carry anti-cheat risk. The preview is unsigned and live testing is ongoing.

Read the [Rust setup and build guide](rust/README.md) before switching. The instructions below cover the stable C# version.

<details>
<summary>Preview the compact Rust interface with sample settings</summary>

![MW2 Control Alpha 4 showing the compact Performance panel, 333 FPS preset and scoreboard ping options](docs/rust-performance.png)

</details>

## Browse and join MW2 US Dedi servers

Open **Servers** on the left. Check the current map, mode, connected players and open seats across all four Mix servers and Free-for-All. Choose **Join** for a specific lobby or **Quick join** for a busy Mix with space. The app rechecks availability before handing the lobby to Steam. It works with live display changes switched off.

![MW2 US Dedi server browser in MW2 Control showing five lobbies with sample player counts and Steam Join buttons](docs/servers.png)

Prefer to use a browser? Check the [MW2 US Dedi live server list](https://mw2.gtafpv.com/#list).

## MW2 FPS and field of view controls

![MW2 Control performance tab with a 240 FPS cap, 80 degree FOV and numeric ping selected](docs/performance.png)

*Screenshots use sample settings and simulated readback. An FPS cap is a target. The game may render fewer frames.*

## Quick start

1. Open [Releases](https://github.com/kannuhbiz/MW2-Control/releases/latest) and download the ZIP ending in `-win-x64.zip`. Compare its SHA-256 hash with `SHA256SUMS.txt` from the same release.
2. Extract the ZIP to a folder you intend to keep. Run **MW2Control.exe** as your normal Windows user. The standalone build includes the Windows .NET runtime.
3. Open **Settings**. MW2 Control searches Steam libraries. If it cannot find your copy, use **Browse** to select `iw4mp.exe`. Run Multiplayer once through Steam to create the game's settings file.
4. Choose **Game settings** to edit saved options with MW2 closed, or choose **Performance** to prepare a display profile. Use **Save profile** to store your changes locally.
5. If you want automatic live changes, read the warning below and choose **Enable live**. To have the app ready when you launch MW2 from Steam, turn on **Settings → Watch for MW2 at Windows sign-in**. Closing the window leaves a tray icon by default.

> [!WARNING]
> Live mode changes display settings in the running game process. New installations start with live changes off. There is no guarantee of anti-cheat compatibility. Review [Valve’s VAC guidance](https://help.steampowered.com/en/faqs/view/571A-97DA-70E9-FF74) and the rules of the server you play on. If you are unsure, leave live mode off and exit the program before playing on a protected server. This project is independent of Valve, Activision and Infinity Ward.

## What you can change

| Area | Controls |
| --- | --- |
| Servers | Five MW2 US Dedi lobbies, player counts, maps, modes, open seats and Steam Quick Join |
| Performance | Frame cap from 60 to 500 FPS, FOV, scale, minimum FOV, and a shortcut to match the saved refresh rate |
| Overlay | Measured FPS, 1% low, frame time, scoreboard ping, jitter, two graphs and an FPS-only view |
| HUD & ping | **Auto / Bars / Numbers**, bar count and interval, network graph, FPS counter, crosshair, teammate names, damage direction, hints and safe area |
| Visuals | Glow, distortion, depth of field, fog, film effects, lighting, reflections, impact marks, casings and texture detail |
| Game settings | Fullscreen, Borderless and Windowed modes, 16 other saved options, and recognized keyboard and mouse bindings |
| Profiles | Four starter presets, up to eight named copies, JSON import/export, reset and per-setting release |
| Console | Search the local catalog, inspect reference values, and edit supported display variables using typed commands |
| Desktop | English and French, dark/light/system themes, notifications, tray controls and local activity history |

![HUD and ping controls with numeric ping selected](docs/hud.png)

### Show the performance overlay

Use **Borderless** or **Windowed** in Game settings. Open **Overlay** and choose **FPS counter**, **Network**, or both. Enable live mode if you accept the risk described above, then choose **Save & apply**. Bring MW2 to the foreground. Press **Ctrl+Shift+F8** to hide or show the panel while playing. The shortcut, corner, size, accent, opacity and distance from the screen edge are customizable.

![MW2 Control performance panel with example measurements](docs/overlay.png)

Choose **Clear** beside **Background opacity** for just the numbers and graphs. **Restore** brings the panel back. Adjust **Text & graph opacity** separately. **Distance from edge** moves the preview inward from the two edges of your selected corner. Choose **Save & apply**, then return to MW2.

The preview uses sample values. See [how the metrics are calculated](docs/FEATURES.md#performance-overlay). Exclusive fullscreen may cover the external window. The network graph needs an active match and fresh ping data.

### Show ping as a number

In **Performance** or **HUD & ping**, select **Numbers**, then **Save & apply** with live mode enabled. **Bars** draws the game's graph. **Auto** releases both overrides. These choices only change how MW2 displays ping on your own scoreboard. They do not adjust network latency or matchmaking.

### Play in a borderless window

Close MW2 and choose **Game settings → Display mode → Borderless → Preview & save**. Confirm the change and launch Multiplayer again. For a borderless window that fills the screen, use the same resolution as your desktop. Choose **Fullscreen** or **Windowed** in the same place to switch back. Live mode can stay off.

### Save an input or audio change

Close MW2. Open **Game settings**, adjust values, then select **Preview & save**. Review the exact changes before confirming. If you choose a key already assigned to another recognized action, the two actions swap. **Undo last save** is available while the file still matches what the editor wrote.

![Game settings showing the native Borderless display option](docs/game-settings.png)

## Frequently asked questions

### Does MW2 Control work with the original Steam version?

Yes, for **Modern Warfare 2 (2009) Multiplayer**, Steam app 10190, on the specific x64 build below. You need an installed copy of the game. This utility does not include the game or replace Steam.

### Can I use a 240 Hz monitor or set a 333 FPS cap?

Choose **Clear 240** or **333 FPS** on Performance, or use **Match Hz** to copy the refresh rate stored in MW2. Actual FPS depends on your hardware and the current scene. The FOV control ranges from 65° to 130°.

### Do I need to enable live changes?

No. You can preview and save game settings while Multiplayer is closed. Live options such as changing the FPS cap and field of view are separate and require explicit opt-in.

## Compatibility

- Windows 10/11 x64 and Steam Multiplayer, app **10190**, tested executable from build **25374019**. Single-player, MW2 (2022), consoles, IW4x and other games are outside this release.
- The app verifies the exact executable fingerprint, variable names and types. A new game update may require a compatibility update. Close other FPS or FOV utilities first.
- **Profile verified** means the requested values were read back successfully. See [the feature guide](docs/FEATURES.md) for settings ranges, status messages, diagnostics and limitations.
- The release is unsigned. Do not bypass Windows or anti-cheat protections to run it.

## Build and test

Use a Windows x64 machine with the .NET 8 SDK, Windows Desktop targeting pack and PowerShell 7. The first standalone build needs access to Microsoft's runtime packs through NuGet.

```powershell
git clone https://github.com/kannuhbiz/MW2-Control.git
Set-Location MW2-Control
pwsh -File .\build.ps1 -Test
```

The single-file executable is written to `dist\MW2Control.exe`. Add `-Small` for a framework-dependent build requiring the .NET 8 Desktop Runtime. The offline tests use fixtures and a fake display session. They do not start MW2, change live values, or edit your real game config.

The optional `Install.ps1` copies the executable to a per-user location and creates a Start menu shortcut. The ZIP also works without running a script. See [updates and removal](docs/FEATURES.md#updates-and-removal).

## Privacy and credits

Profiles and recent activity stay on your PC. The Servers tab fetches a [public status file](https://mw2.gtafpv.com/api/status.json) over HTTPS while the tab is visible. The server receives ordinary connection information such as your IP address. MW2 Control sends no profiles, player IDs, cookies or game data in that request. Steam handles joining. No website login is needed. Do not attach personal configuration files, backups or private logs to public issues.

The original code is released under the [MIT License](LICENSE). [Lindra Market](https://github.com/PierroD/Market) was a feature reference. [Anders Blomqvist’s MW2 FPS Unlocker](https://github.com/andersblomqvist/mw2-fps-unlocker) provided a cross-check for FPS and FOV compatibility. Its [MIT notice](NOTICE.txt) is included. The game, its trademarks and its assets belong to their respective owners.
