# MW2 Control 2.1 feature guide

## Servers

This tab sits below Performance. It lists **MW2 US Dedi Mix 1–4** and **Mix FFA** from the [community homepage](https://mw2.gtafpv.com/). It is specific to MW2 (2009) Steam Multiplayer, app 10190. You can browse without starting MW2 or enabling live display changes.

- **Join** opens the selected lobby in Steam. A lobby marked **Direct join** still accepts direct connections. **Quick join** prioritizes the busiest available Mix accepting searches and uses the lower Mix number to break ties. If only direct lobbies have space it can select one of those. FFA always has its own button.
- The count shows players in the game. Someone who is still loading already holds a seat, shown as **reserved**. A lobby can therefore be full while the count is short of capacity, for example **9 / 16, 0 open, 7 reserved**.
- Status refreshes about every four seconds while Servers has focus. Switching away, changing tabs, minimizing or closing the window cancels polling. **Refresh** fetches the list on demand.
- The app asks for a new reading when you click. If a match ends, the roster is incomplete, or the data is stale, wait for the next update. The app never substitutes a different server for a direct selection. Steam handles final admission and a seat can fill before the game joins.
- If Steam fails to open, check that the desktop Steam client is installed, signed in and registered to handle Steam links. Try the [website server list](https://mw2.gtafpv.com/#list) for comparison.

The app discards the roster after validating the count. For a one-time check, `MW2Control.exe --check-servers` reads the public feed and writes an aggregate report to `check-results.txt` in the current directory without opening a Steam link.

## Display profiles

| Factory preset | FPS limit | FOV | Other overrides |
| --- | ---: | ---: | --- |
| Clear 240 | 240 | 80° | Glow, distortion and depth of field off |
| Balanced 144 | 144 | 80° | Game values |
| 333 FPS | 333 | 80° | Same visual changes as Clear 240 |
| Stock | Game | Game | None |

**Match Hz** copies MW2's saved refresh rate into the FPS limit when it is between 60 and 500. FOV spans 65–130°, scale spans 0.5–2.0, and minimum FOV spans 1–120°. Keep the minimum at or below the selected FOV.

**Profiles → Duplicate** creates a named copy of the selected profile. **Reset preset** restores its factory values. **Profiles → Export selected** saves the current display profile as JSON. **Import JSON** replaces the current slot in the editor. Choose **Save profile** or **Ctrl+S** to save your changes. To leave all settings under game control, select an empty **Stock** profile.

## Performance overlay

The panel is a separate transparent, click-through window. It follows the active MW2 client area and hides when another app has focus. It stays up through lag spikes, match ends and map loads. Use **Borderless** or **Windowed**. An exclusive fullscreen game can bypass desktop composition. In **Overlay**, turn on **FPS counter** or **Network** and choose **Save profile**. Live mode is required. The switches are saved with the active profile. Older profiles keep their existing preferences.

![Overlay editor with example readings](overlay-editor.png)

Choose a corner, size (60–200%) and accent color. These layout preferences are local to the device. **FPS only** shows a small counter. **Ctrl+Shift+F8** toggles visibility while the game has focus. Choose another key or disable the shortcut if it conflicts with other software.

| Layout control | Effect |
| --- | --- |
| Background opacity | Set 0–100%. **Clear** hides the background. **Restore** returns to the last nonzero value. |
| Text & graph opacity | Set 15–100% independently. For the brightest text over gameplay, try 100% with a clear background. A clear background adds a soft shadow behind the text. |
| Distance from edge | Set 0–200 logical pixels from both edges of the selected corner. At the top right, increasing the value moves the panel left and down. Windows display scaling applies. |

The scaled preview follows the sliders and corner selection. Use **Save profile** and return to the game to see the new placement. MW2 Control keeps the overlay within the game window. Existing v1.3.0 profiles initially use their old opacity for both layers.

| Reading | Meaning |
| --- | --- |
| FPS | Average rate of game frame presentations over the most recent second. On systems where Windows tracing is unavailable, the app estimates FPS from the game loop counter. |
| 1% low | Reciprocal of the mean of the slowest 1% of frame intervals retained over the last five seconds, once at least 100 intervals are available. Requires Windows frame timing, which standard accounts often cannot use. The reading is hidden without it. |
| Frame ms | Mean frame interval in milliseconds. The upper graph shows the recent history of this measurement. |
| Ping | Local player's scoreboard reading in milliseconds while game snapshots are updating, labeled **PING**. Until the scoreboard has a value, the measured snapshot delay is shown and labeled **LIVE**. Unknown or stale values appear as a dash. |
| Jitter | Mean absolute change between consecutive snapshot delays over up to ten seconds. |

The lower graph shows the delay the game measures for each snapshot. MW2 refreshes the scoreboard number only now and then, so the graph can move while the number stays the same. Each plot is scaled to the range it shows. A gap means data was unavailable. No packet-loss estimate is inferred from missed updates. Both opacity sliders apply only to the overlay. MW2's host-created teammate skulls have no verified separate client-side opacity setting.


Frame timing comes from an in-memory Windows event session for the selected game process. The overlay hides when the game loses focus. No screenshots or trace files are saved during gameplay.

## HUD and ping

MW2 Control uses the game's own scoreboard presentation options. **Bars** enables the graph and disables numeric text. **Numbers** does the reverse. **Auto** returns control to the game. The setting is part of the active profile. Per-bar intervals and bar count only have a visible effect with the graph. The network graph and FPS counter can be changed separately. Safe area fields accept 0.8–1.0.

The app can show or hide the standard crosshair, dynamic crosshair behavior, teammate names, damage direction, and climbing and breath hints. The game decides when it draws each element. Optional renderer controls affect the entire scene. Texture detail can affect more than camouflage. Check server rules before changing visual options.

## Editing saved game options

### Display mode

Close MW2, then go to **Game settings → Display mode** and select **Fullscreen**, **Borderless** or **Windowed**. Select **Preview & save**, review the changes and confirm. Restart MW2 for the change to take effect.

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


The Console limits changes to supported profile settings. **Save profile** commits the selected values.

## Connection status and troubleshooting

- **Live settings off** means the watcher is paused. Check **Settings → Live display changes**.
- **Waiting for MW2** means the watcher has not detected Multiplayer. Launch through Steam. If needed, use **Settings → Detect** or **Browse**.
- **Waiting for stable play** appears while the game is loading or regaining focus. The watcher waits for the game to settle before applying a profile.
- **Other controller active** or **Multiple games** pauses changes to prevent conflicts. Close extra controllers or game instances.
- **HUD warning** pauses live changes for the current game session. Restart the game when convenient.

The supported `iw4mp.exe` SHA-256 is `926f8a47959f2b24420898d07f599883e0866050d42d5289f94eef546a4a3492`. Run `MW2Control.exe --check` for a local configuration check. It writes `check-results.txt` in the current directory.

## Updates and removal

**Settings → Check for updates** asks GitHub for the newest release. **Install** downloads it, checks it against the release, replaces the installed copy and reopens the app. Your startup choice, shortcuts and profiles are kept, and the previous program file is removed. With MW2 open, the update waits until the game and the settings window are closed. Save or revert your edits first. The settings window also looks once when it opens and shows **Update** in the sidebar. **Settings → Automatic update check** turns that off. If a release cannot be installed this way, the button opens its download page.

See [the setup guide](../rust/README.md#install-and-update) for startup and removal instructions.
