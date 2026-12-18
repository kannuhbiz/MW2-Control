# Release notes

## [2.1.2](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.2) · Update recovery and server browser reliability

- Restore a verified previous tray app if an upgrade fails to launch.
- Let users retry interrupted checks and downloads, bound release checks to 30 seconds, and verify the executable again at launch.
- Account for slow lobby responses when offering a join and support Windows system proxy settings for server lists and updates.

## [2.1.1](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.1) · Field of view stays at respawn, setup repairs

- Keep your FOV when you respawn. MW2 sets it back to 65 at every spawn, and earlier versions restored it up to half a second later.
- Keep **FOV scale** the same way through joins and match ends.
- Install again when the program file is missing but its install record is still there. Recover from an update that was cut off.
- Keep the saved file when Windows fails half-way through replacing it.
- Bring back an overlay hidden with the shortcut when the shortcut is set to Off. See the [2.1.1 release notes](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.1).

## [2.1.0](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.0) · Updates from inside the app, overlay repairs

- Check for a newer release from **Settings** or the tray menu and install it in place. Downloads are checked against the release. Startup choice, shortcuts and profiles are kept. The previous program file is removed.
- Wait for MW2 and the settings window to close before installing. Leave unsaved edits alone.
- Keep the overlay and its graphs through lag spikes, match ends and map loads. Draw clean text and lines at every opacity.
- Draw the ping graph and jitter from the delay measured for every snapshot. The scoreboard number can stay the same for minutes.
- Hide **1% low** where Windows does not allow frame timing. Scale graphs to the range they show.
- Restore the tray icon after Windows Explorer restarts. Look for MW2 again when the first attempt fails.
- Update cleanly from an unpacked 1.x copy and after an interrupted cleanup. Keep untouched FOV scale values unchanged.
- Show reserved seats in **Servers**. See the [2.1.0 release notes](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.0).

## [2.0.0](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.0.0) · Native Rust client for Windows x64

- Split the tray watcher from the settings panel. Close the panel with **X** and quit the full app using **Exit** in the tray.
- Added a per-user installer that updates recognized builds in place. Windows startup and automatic live display settings default to on for new installations. Existing opt-outs are preserved.
- Made all ten tabs more compact, limited Console and Activity to visible rows, and paused server refreshes when the panel loses focus.
- Added checks for focus changes, map transitions and conflicting controllers. See the [2.0 release notes](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.0.0).

## 1.4.0 · MW2 US Dedi server browser

- Added **Servers** just below Performance. All five lobbies show current player counts, mode, map and available slots.
- Added direct Steam Join and Quick Join for the busiest eligible team lobby. Full lobbies, stale updates and map transitions disable the affected join buttons.
- Added an on-demand status check and English and French layouts. Browsing requires no website login and works with live settings disabled.
- The Servers tab reads the public MW2 US Dedi status feed only while open and visible. No profile data is sent.

## 1.3.1 · Transparent overlay and corner preview

- Added a separate **Background opacity** slider and **Clear / Restore** button. At 0%, only the readings, labels and graph lines remain.
- **Text & graph opacity** adjusts the foreground independently. Both layers inherit the previous opacity when upgrading.
- Renamed **Edge inset** to **Distance from edge**. The scaled preview now follows the selected corner and moves when the slider changes.
- Added pixel, placement, persistence and localized editor checks, including the compact FPS-only view.

## 1.3.0 · Performance overlay

- Replaced the old FPS and network switches with a separate click-through panel. Existing profiles carry over automatically.
- Added measured FPS, 1% lows, average frame time, scoreboard ping, jitter, rolling graphs and a compact FPS-only view.
- Choose size, opacity, accent color, corner and margin. The show/hide shortcut defaults to Ctrl+Shift+F8.
- Added a read-only overlay diagnostic, engine counter fallback, stale-data handling and tests for measurement, profile compatibility and window behavior.
- Borderless or windowed mode is recommended. Network values require a live match. The graph does not infer packet loss or alter matchmaking.

## 1.2.0 · Borderless window mode

- Choose Fullscreen, Borderless or Windowed in Game settings. A shortcut in Settings opens the same selector.
- Preview and undo display changes using the existing config backup. The game must be closed to save. The selected mode applies on the next launch.
- Keep the save controls in view while scrolling. The read-only diagnostic now reports the saved display mode.
- Added coverage for all nine display transitions, mixed edits, invalid or duplicate entries, and the English and French display controls.

## 1.1.0 · First public Windows build

- Detect Steam libraries and verify MW2 (2009) Multiplayer build 25374019 before applying changes.
- Choose numeric scoreboard ping or bars from Performance or HUD & ping. Control the network graph, safe area, teammate labels, crosshair and hints.
- Keep up to eight named profiles alongside four starter presets. Match the saved refresh rate and share display presets as JSON.
- Edit supported settings and key assignments while MW2 is closed. Preview changes, preserve custom bindings and undo the most recent save.
- Start with live features off on new installations. Enable monitoring on demand and choose whether to start at Windows sign-in.
- Run an optional read-only compatibility report with `--diagnose`. Includes English and French, three theme choices and a self-contained x64 build.

### Verification scope

The local build check recognized all 29 display variables on a supported Steam installation. Tests cover simulated apply and restore, the two scoreboard switches, rejected inputs, alternate libraries, configuration round trips, key conflicts and eight rendered views. No live match or anti-cheat compatibility test was performed. The game can vary how it displays a setting by map, mode and screen.
