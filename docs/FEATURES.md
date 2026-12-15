# MW2 Control feature guide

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
- **Profile verified** shows how many requested values were confirmed. It cannot measure rendered FPS, server tick rate, or actual network quality.

The supported `iw4mp.exe` SHA-256 is `926f8a47959f2b24420898d07f599883e0866050d42d5289f94eef546a4a3492`. For a local read-only check run `MW2Control.exe --diagnose` from the extracted folder. The report is written to `%LOCALAPPDATA%\MW2Control\diagnostics.txt`. This mode does not launch MW2 or apply any changes.

## Updates and removal

Choose **Exit and restore** in the tray before replacing the binary. Keep the same folder and filename if startup is enabled. If moving the EXE, turn off automatic startup before the move and re-enable it from the new location. The watcher checks for a game about every two seconds. During play it compares the selected settings with the game about twice per second.

The app attempts to restore values it still controls on pause or exit. A game restart, another tool or an unexpected shutdown can prevent restoration. The game itself may archive some settings. Use **Stock** and verify in-game settings if needed.

To uninstall, disable **Watch for MW2 at Windows sign-in**, undo any saved config edits you want to revert, and choose **Exit and restore**. Remove the application files and the optional Start menu shortcut. Profiles and the local activity log live in `%LOCALAPPDATA%\MW2Control`. Keep that folder if you plan to reinstall.
