# Release notes

## 1.1.0 · First public Windows build

- Detect Steam libraries and verify MW2 (2009) Multiplayer build 25374019 before applying changes.
- Choose numeric scoreboard ping or bars from Performance or HUD & ping. Control the network graph, safe area, teammate labels, crosshair and hints.
- Keep up to eight named profiles alongside four starter presets. Match the saved refresh rate and share display presets as JSON.
- Edit supported settings and key assignments while MW2 is closed. Preview changes, preserve custom bindings and undo the most recent save.
- Start with live features off on new installations. Enable monitoring on demand and choose whether to start at Windows sign-in.
- Run an optional read-only compatibility report with `--diagnose`. Includes English and French, three theme choices and a self-contained x64 build.

### Verification scope

The local build check recognized all 29 display variables on a supported Steam installation. Tests cover simulated apply and restore, the two scoreboard switches, rejected inputs, alternate libraries, configuration round trips, key conflicts and eight rendered views. No live match or anti-cheat compatibility test was performed. The game can vary how it displays a setting by map, mode and screen.
