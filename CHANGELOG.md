# Release notes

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
