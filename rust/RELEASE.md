# MW2 Control 2.1.0

[Download for Windows x64](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.0/MW2-Control-v2.1.0-win-x64.zip) · [Installation guide](https://github.com/kannuhbiz/MW2-Control/blob/v2.1.0/rust/README.md) · [Checksums](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.0/SHA256SUMS.txt)

**MW2 Control**, the Rust app for **Modern Warfare 2 (2009) Multiplayer on Steam**, can now update itself, and the overlay is repaired. Your profiles and settings carry over.

## Updates from inside the app

- **Settings → Check for updates** asks GitHub for the newest release. The tray menu has the same entry. When there is one, **Install** downloads it, checks its size and SHA-256 against the release, replaces the installed copy and reopens the app.
- Your **Start with Windows** choice, Start menu shortcut, profiles and settings stay as they are. The previous program file and the downloaded installer are removed afterwards. So are 1.x program files that older installers left in the install folder.
- With MW2 open, the update waits until you close the game and the settings window. Unsaved edits are never discarded. A download that does not match the release is deleted and nothing changes.
- The settings window also looks once when it opens and shows **Update** in the sidebar when there is a newer version. **Settings → Automatic update check** turns that off. The tray watcher itself never uses the network.

## Overlay

- Stays up through lag spikes, match ends and map loads. Version 2.0.0 hid it each time and cleared the graphs.
- Text and graph lines have clean edges at every opacity. A clear background adds a soft shadow, so readings stay legible over a bright sky.
- The ping graph and jitter follow the delay that MW2 measures for every snapshot. The scoreboard number they used before can stay the same for minutes, which left the graph flat and jitter at 0.0.
- Graphs scale to the range they show, so small changes are visible again.
- **1% low** is hidden when Windows does not allow frame timing for your account, instead of staying empty.

## Fixes

- The tray icon returns after Windows Explorer restarts.
- Moving between tabs no longer changes an FOV scale you did not touch, and saved profiles with such values load again.
- Setup replaces the sign-in shortcut of an unpacked 1.x copy, which used to block the update. A leftover from a finished update no longer blocks the next one.
- The watcher looks for MW2 again if the game was installed, moved or on a drive that was not connected at first. A missing drive no longer locks your settings.
- Starting MW2 from the tray menu no longer keeps the app from updating or exiting.
- Server rows show seats held by someone who is not in the match yet, for example **9 / 16, 0 open, 7 reserved**. One missed update keeps the list on screen, and the buttons no longer flicker.
- The **Saved** message clears as soon as you edit again. More messages are available in French.

## Installation

1. Close MW2 and save your edits in the settings panel.
2. Download and extract the **win-x64 ZIP**. Run **MW2Control.exe** once. No administrator rights or .NET runtime are required. An installed 2.0.0 copy is replaced and keeps its startup choice. Version 2.0.0 has no update button, so this step is needed one last time. Later versions install from **Settings**.
3. On a first installation, open **Settings** before playing. **Start with Windows** and **Live display changes** are on by default. You can turn either off immediately.

The executable is unsigned. Live display controls support Steam build 25374019. Third-party game tools can carry anti-cheat risk. For the external overlay, use borderless or windowed mode.

[Report a problem](https://github.com/kannuhbiz/MW2-Control/issues/new) with your app version and what happened. Keep personal configuration files, account details and raw logs out of public reports.
