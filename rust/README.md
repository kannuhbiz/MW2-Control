# MW2 Control • 2.1.2

MW2 Control is a Rust desktop client for the Steam edition of Modern Warfare 2 Multiplayer (2009) on Windows x64. It includes FPS and FOV profiles, a compact HUD and overlay editor, a browser for the five MW2 US Dedi lobbies, and a searchable console reference.

**Before you play.** The Windows executable is unsigned. Live display changes are on by default for new profiles. Third-party tools can carry anti-cheat risk. Only Steam build 25374019 is supported for live display controls.

## Install and update

The in-app updater checks public releases only. If a check or download is interrupted, you can retry in **Settings**. The server list and updater use supported Windows proxy settings and still require a valid HTTPS certificate. Some networks that replace certificates may block either feature.

1. Close MW2, save any edits and exit the older C# watcher if you use it. Extract the ZIP and run `MW2Control.exe` once. No administrator rights or .NET installation are required.
2. The first launch installs the app for the current user in `%LOCALAPPDATA%\Programs\MW2 Control`. It creates a Start menu shortcut and enables a single tray watcher at Windows sign-in. **Settings → Start with Windows** changes that preference immediately. Downloading the file alone makes no change. The optional `--install-after-game` command waits for the current MW2 process and an open settings panel to close before running a one-time update. A new game launching during that wait blocks the update. It creates no scheduled task.
3. To update, open **Settings → Check for updates** or the same entry in the tray menu, then choose **Install**. The app downloads `MW2Control.exe` from the newest GitHub release into `%LOCALAPPDATA%\MW2Control-Rust\update`, keeps it only if its size and SHA-256 match the release, and runs it as the installer. With MW2 open it waits for the game and the settings panel to close. Afterwards the downloaded installer, the previous program file and recognized 1.x program files in the install folder are removed. The settings panel also looks for a newer release once when it opens. **Settings → Automatic update check** turns that off. Running a downloaded executable by hand works as before. Setup checks the installed copy, replaces a recognized version in place and retains the startup choice. It requests a normal close of older versions and honors unsaved-edit prompts. If the old app stays open, save and close it before retrying. An unexpected existing file, shortcut or newer installation blocks replacement. Other personal files and downloaded ZIPs are left alone.
4. Open **MW2 Control** from Start or the tray. **X** releases the settings panel and leaves the watcher in the tray. **Right-click tray icon → Exit** closes both. Unsaved edits require confirmation. Restarting MW2 resets any session-only settings that could not safely be restored.
5. To remove the app, turn off **Start with Windows**, exit through the tray, and remove the installed program and Start menu shortcut. Your settings stay in `%LOCALAPPDATA%\MW2Control-Rust` unless you choose to remove them separately.

## Profiles and controls

The first Rust launch reads compatible C# profiles from `%LOCALAPPDATA%\MW2Control\profiles.json`. It leaves the original file intact. An existing On or Off preference is respected. For a new installation, the watcher automatically applies the selected profile when the verified game is stable and in front. **Settings → Live display changes** switches this feature on or off immediately without saving other pending edits. The tray menu can also pause or resume the watcher. Selecting an empty Stock profile leaves the game’s settings alone. If a saved file is unreadable, the app pauses live changes. Use a single controller at a time.

The default panel is 960 × 640. Open **Visuals** or **HUD & ping** for compact rows with the value at the right. Choose **Game** or **Auto** to use the game's value. Hover for details, click a number to type, or drag to adjust. **Ctrl+S** saves a profile or reviews changes on the Game settings page. The keyboard and mouse section expands on demand. Use borderless or windowed mode for the external overlay. Use **Save profile** to persist edits. The watcher picks up the saved profile automatically.

## Design

- A Win32 tray watcher and a separate Rust settings panel share one executable. The panel is launched on demand and exits on close. With live mode disabled the watcher needs no recurring game timer.
- Live mode uses one process snapshot per check. It waits for stable foreground play, stops changes during transitions, checks the display setting again before changing it and pauses on the known HUD fault. Selection, conflict and profile checks run locally.
- MW2 itself sets the field of view back to 65 at every spawn, and the FOV scale back to 1 when you join and when a match ends. For these two settings the watcher also narrows the game's own limits to the profile value, so the game declines its reset and the view does not snap. Switching live mode off, or removing the setting from the profile, gives the game its limits back. Exit from the tray does not put anything back: the values and these two limits stay as they are until MW2 restarts. To restore first, switch live mode off and go back into the match until the status reads Off.
- The update check and download run only in the settings panel, over HTTPS to GitHub and its file servers. Other redirects are refused. The watcher never uses the network.
- The panel uses egui and OpenGL. The Servers view fetches the public status URL only while focused. Leaving the page, minimizing or switching away drops the worker and cancels a pending join. Quick Join rechecks the lobby before opening Steam. The list is read-only until you click Join.
- The Console shows the visible portion of a 1,777-entry reference and delays search until typing pauses. Only the 29 supported controls accept edits. Key reassignment, display modes and supported config changes are reviewed before saving. Editing the game config requires a closed game. The same file and backup convention as v1 is used for those explicit changes.
- Overlay frame timing uses a process-filtered Windows event session. If unavailable the game frame counter is the fallback. The 1% low readout needs a frame timing stream and is hidden without one. Ping shows the local scoreboard reading. The ping graph and jitter use the delay the game measures for each snapshot. No frame captures are written. Ctrl + Shift + F8 is the default visibility shortcut.

## Build and verify

From the `rust` directory in the source archive, use a recent stable x64 Rust MSVC toolchain and the Windows SDK. The icon and text catalogue are embedded from the sibling `src` directory. The build needs no C# compiler.

~~~powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --release --locked --all-targets --all-features -- -D warnings
~~~

The output is `target\release\MW2Control.exe`. Tests generate offline views and temporary game files only under `run-test`. `--check` reads the existing profile and game configuration and writes `check-results.txt` to the current directory. `--check-servers` additionally checks the public list once without joining. One ignored test, `the_real_release_page_answers`, reads the public release page on GitHub when run by name. `--idle-test` runs a short hidden process-detection probe without a tray icon or live writes, then exits. The optional `bench-panel` feature enables a separate offscreen rendering benchmark for development. The default build excludes it.

The project uses the MIT license. See `LICENSE` and `NOTICE.txt` for acknowledgements. Dependency notices accompany the Windows release.
