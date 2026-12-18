# MW2 Control 2.1.1

[Download for Windows x64](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.1/MW2-Control-v2.1.1-win-x64.zip) · [Installation guide](https://github.com/kannuhbiz/MW2-Control/blob/v2.1.1/rust/README.md) · [Checksums](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.1/SHA256SUMS.txt)

**MW2 Control**, the Rust app for **Modern Warfare 2 (2009) Multiplayer on Steam**, now keeps your field of view when you respawn. With 2.1.0 installed, use **Settings → Check for updates**.

## Field of view

- Your FOV stays in place when you respawn. MW2 sets it back to 65 at every spawn. Earlier versions restored it up to half a second later, which showed as a zoom-out after each spawn.
- **FOV scale** is kept the same way. MW2 sets it back to 1 when you join and when a match ends.
- The app narrows the game's own limits for these two settings to your value, so the game declines its reset. Switching **Live display changes** off, or removing the setting from your profile, gives the game its limits back. Exit from the tray does not put anything back: your values and these two limits stay until you restart MW2. To restore first, switch **Live display changes** off and go back into the match until the status reads Off.

## Repairs

- Setup installs again when the program file is missing but its install record is still there, for example after an antivirus removed it. Before, every later run stopped with an error.
- An update that was cut off no longer blocks the next one, and the remaining setup error says what to do.
- A save can no longer leave you without the file when Windows fails half-way through replacing it.
- An overlay hidden with the shortcut comes back when you set the shortcut to Off.

Everything else is as in [2.1.0](https://github.com/kannuhbiz/MW2-Control/releases/tag/v2.1.0): updates from inside the app, the repaired overlay and the setup fixes.

## Installation

1. With 2.1.0: open **Settings → Check for updates**, then **Install**. With MW2 open, the update waits until you close the game and the settings window.
2. With 2.0.0 or older, or for a first installation: close MW2, download and extract the **win-x64 ZIP** and run **MW2Control.exe** once. No administrator rights or .NET runtime are required. Your profiles, settings and startup choice are kept.
3. On a first installation, open **Settings** before playing. **Start with Windows** and **Live display changes** are on by default. You can turn either off immediately.

The executable is unsigned. Live display controls support Steam build 25374019. Third-party game tools can carry anti-cheat risk. For the external overlay, use borderless or windowed mode.

[Report a problem](https://github.com/kannuhbiz/MW2-Control/issues/new) with your app version and what happened. Keep personal configuration files, account details and raw logs out of public reports.
