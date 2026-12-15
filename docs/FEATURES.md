# MW2 Control feature guide

## Servers

This tab sits below Performance. It lists **MW2 US Dedi Mix 1–4** and **Mix FFA** from the [community homepage](https://mw2.gtafpv.com/). It is specific to MW2 (2009) Steam Multiplayer, app 10190. You can browse without starting MW2 or enabling live display changes.

- **Join** opens the selected lobby in Steam. A lobby marked **Direct join** still accepts direct connections. **Quick join** prioritizes the busiest available Mix accepting searches and uses the lower Mix number to break ties. If only direct lobbies have space it can select one of those. FFA always has its own button.
- The count shows players in the game. Someone still loading can reserve an open slot. A lobby may therefore be full even when the count appears short of capacity.
- Status refreshes about every four seconds while Servers is visible. Changing tabs, minimizing or closing the window cancels polling. **Refresh** fetches the list on demand.
- The app asks for a new reading when you click. If a match ends, the roster is incomplete, or the data is stale, wait for the next update. The app never substitutes a different server for a direct selection. Steam handles final admission and a seat can fill before the game joins.
- If Steam fails to open, check that the desktop Steam client is installed, signed in and registered to handle Steam links. Try the [website server list](https://mw2.gtafpv.com/#list) for comparison.

The app discards the roster after validating the count. For a one-time check, `MW2Control.exe --check-servers` reads the public feed and writes an aggregate report to `%LOCALAPPDATA%\MW2Control\servers.txt` without opening a Steam link.

## Display profiles

| Factory preset | FPS limit | FOV | Other overrides |
| --- | ---: | ---: | --- |
| Clear 240 | 240 | 80° | Glow, distortion and depth of field off |
| Balanced 144 | 144 | 80° | Game values |
| 333 FPS | 333 | 80° | Same visual changes as Clear 240 |
| Stock | Game | Game | None |

**Match Hz** copies MW2's saved refresh rate into the FPS limit if it is between 60 and 500. This may differ from the current desktop refresh rate. **333 FPS** is a selectable cap. This project makes no claim about a jump-height threshold. FOV spans 65–130°, scale spans 0.5–2.0, and minimum FOV spans 1–120°. Keep the minimum at or below the selected FOV. The original FOV scale and minimum are left alone by the starter presets.

Use **Profiles → Duplicate** before experimenting to keep a named copy. Selecting **Stock** clears that slot. Selecting **333 FPS** restores the 333 cap in that slot. **Reset preset** restores the factory values. **Clear** releases the selected custom profile's overrides. Use **Save profile** or **Save & apply** to commit changes. Ctrl+S also saves. Game settings have their own preview and save workflow.

**Settings → Export** saves just the selected display profile. Import replaces the current slot in the editor. Use a duplicate if you want to keep the current slot. Files are limited to 64 KiB. Unknown options, invalid ranges and conflicting ping values are rejected. Check a profile's name before sharing it.

## Performance overlay

The panel is a separate transparent, click-through window. It follows the active MW2 client area and hides when another app has focus. Use **Borderless** or **Windowed**. An exclusive fullscreen game can bypass desktop composition. In **Overlay**, turn on **FPS counter** or **Network** and choose **Save & apply**. Live mode is required. The switches are saved with the active profile. Older profiles keep their existing preferences.

![Overlay editor with example readings](overlay-editor.png)

Choose a corner, size (60–200%) and accent color. These layout preferences are local to the device. **FPS only** shows a small counter. **Ctrl+Shift+F8** toggles visibility while the game has focus. Choose another key or disable the shortcut if it conflicts with other software.

| Layout control | Effect |
| --- | --- |
| Background opacity | Set 0–100%. **Clear** hides the fill, outline, accent stripe, graph guides and divider. **Restore** returns to the last nonzero value. |
| Text & graph opacity | Set 15–100% independently. For the brightest text over gameplay, try 100% with a clear background. |
| Distance from edge | Set 0–200 logical pixels from both edges of the selected corner. At the top right, increasing the value moves the panel left and down. Windows display scaling applies. |

The scaled preview follows the sliders and corner selection. Use **Save & apply** and return to the game to see the new placement. MW2 Control keeps the overlay within the game window. Existing v1.3.0 profiles initially use their old opacity for both layers.

| Reading | Meaning |
| --- | --- |
| FPS | Average rate of game frame presentations over the most recent second. On systems where Windows tracing is unavailable, the app estimates FPS from the game loop counter. |
| 1% low | Reciprocal of the mean of the slowest 1% of frame intervals retained over the last five seconds, once at least 100 intervals are available. Requires presentation timing. |
| Frame ms | Mean frame interval in milliseconds. The upper graph shows the recent history of this measurement. |
| Ping | Local player's scoreboard reading in milliseconds while game snapshots are updating. Unknown, stale or placeholder values appear as a dash. |
| Jitter | Mean absolute change between consecutive sampled scoreboard readings over up to ten seconds. Game-side smoothing can hide short spikes. |

The lower graph shows recent ping. Each plot is independently scaled. A gap means data was unavailable. No packet-loss estimate is inferred from missed updates. Both opacity sliders apply only to the overlay. MW2's host-created teammate skulls have no verified separate client-side opacity setting.

The app uses [Microsoft TraceEvent](https://github.com/microsoft/perfview) to collect transient Windows D3D9 or DXGI presentation timings for the selected game process. It does not capture screenshots or packets, inject graphics code, or write event trace files. **Activity** records source and visibility transitions. The `Engine` source indicates the fallback. Use `MW2Control.exe --check-overlay` with Multiplayer running to write a short local summary in `%LOCALAPPDATA%\MW2Control\overlay-check.txt`.

For a fresh sample, run the diagnostic with exactly one MW2 process open. If MW2 is closed, the summary reports that it is waiting for the game. The diagnostic exits with status 3 and does not launch MW2.

## HUD and ping

MW2 Control uses the game's own scoreboard presentation options. **Bars** enables the graph and disables numeric text. **Numbers** does the reverse. **Auto** returns control to the game. The setting is part of the active profile. Per-bar intervals and bar count only have a visible effect with the graph. The network graph and FPS counter can be changed separately. Safe area fields accept 0.8–1.0.

The app can show or hide the standard crosshair, dynamic crosshair behavior, teammate names, damage direction, and climbing and breath hints. The game decides when it draws each element. Optional renderer controls affect the entire scene. Texture detail can affect more than camouflage. Check server rules before changing visual options.

## Editing saved game options

### Display mode

Close MW2, then choose **Game settings → Display mode**. You can also open this page from **Settings → Display mode**. Select **Fullscreen**, **Borderless** or **Windowed** and choose **Preview & save**. The setting applies to the next launch, even with live mode off.

Borderless uses the game's native `windowed (no border)` value. It preserves the current resolution, monitor, refresh rate and window position. If the window is smaller than the desktop, set the resolution to match your desktop in MW2. The app leaves an unrecognized, missing or duplicate display-mode entry untouched. Save graphics options in the game first to have MW2 generate a supported entry.

### Other options

Only the verified Steam installation's existing `players\config_mp.cfg` is eligible. Run Multiplayer once to create the file. Quit Multiplayer before applying changes.

| Group | Available settings |
| --- | --- |
| Input | Sensitivity, mouse smoothing and mouse acceleration |
| Sound | Master volume, cinematic volume and equalization |
| Chat and feed | Chat lines, chat duration in ms, feed lines and feed duration in seconds |
| Presentation | Blood effects, FPS labels, VSync, shadows, gamma and sun effects |

Expand **Keyboard & mouse bindings** to change a recognized action. Selecting an occupied supported key swaps the assignments. The editor preserves custom command strings, ambiguous entries and reserved keys. It does not add commands or macros. Some keys may be absent from the menu for this reason.

Only supported, uniquely defined numeric entries within the editor's ranges appear. Review the proposed changes before saving. File bytes outside edited values and keys are preserved. The last local backup and its hash marker are stored beside the config as `config_mp.cfg.mw2control.bak` and `config_mp.cfg.mw2control.sha256`. Treat backups as private. If another application changes the file, reload and review again. Automatic undo is refused if the saved file or its backup has changed. The editor keeps one previous version.

## Typed console

Search by variable name. Gold entries are editable. Reference-only entries show available type and default metadata. Reference data does not describe the currently running match. Use the Up and Down keys for recent commands.

```text
get com_maxfps
set com_maxfps 240
set cg_fov 80
set cg_scoreboardPingText 1
reset cg_scoreboardPingText
```

The console changes the selected profile. Use **Save & apply** to commit. It accepts no arbitrary engine commands, scripts or shell input. Resetting either ping switch releases both.

## Connection status and troubleshooting

- **Paused** means live edits are disabled. Existing installations retain their preference when updating.
- **Waiting for MW2** means the watcher has not found Multiplayer. Launch through Steam. If needed use **Settings → Detect** or **Browse**.
- **Unknown game build** means the executable location or fingerprint did not match. Use the supported build and check for a new release after a Steam update.
- **Other unlocker open** or **Multiple MW2 games** pauses the watcher until the conflict is resolved. Close competing tools before using this one.
- **Check settings** indicates one or more variables could not be read back. Try releasing the setting. The game may restrict some options in specific states.
- **Profile verified** counts confirmed native display variables. The external overlay has separate visibility and timing status in **Activity**.

The supported `iw4mp.exe` SHA-256 is `926f8a47959f2b24420898d07f599883e0866050d42d5289f94eef546a4a3492`. For a local read-only check run `MW2Control.exe --diagnose` from the extracted folder. The report is written to `%LOCALAPPDATA%\MW2Control\diagnostics.txt`. This mode does not launch MW2 or apply any changes.

## Updates and removal

Choose **Exit and restore** in the tray before replacing the binary. Keep the same folder and filename if startup is enabled. If moving the EXE, turn off automatic startup before the move and re-enable it from the new location. The watcher checks for a game about every two seconds. During play it compares the selected settings with the game about twice per second.

The app attempts to restore values it still controls on pause or exit. A game restart, another tool or an unexpected shutdown can prevent restoration. The game itself may archive some settings. Use **Stock** and verify in-game settings if needed.

To uninstall, disable **Watch for MW2 at Windows sign-in**, undo any saved config edits you want to revert, and choose **Exit and restore**. Remove the application files and the optional Start menu shortcut. Profiles and the local activity log live in `%LOCALAPPDATA%\MW2Control`. Keep that folder if you plan to reinstall.
