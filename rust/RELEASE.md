# MW2 Control 2.1.2

[Download for Windows x64](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.2/MW2-Control-v2.1.2-win-x64.zip) · [Installation guide](https://github.com/kannuhbiz/MW2-Control/blob/v2.1.2/rust/README.md) · [Checksums](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.1.2/SHA256SUMS.txt)

This update improves installation recovery and the server browser for **Modern Warfare 2 (2009) Multiplayer on Steam**. Your profiles, startup preference and gameplay settings carry over from 2.1.1.

## What changed

- If Windows cannot launch the replacement app, setup rolls back the program, installation record and shortcuts. It can restart the previous tray app if setup stopped it and the restored copy passes verification.
- Interrupted checks and downloads release the update controls so you can retry. Checking for a release has a 30-second deadline. Downloads get more time.
- The updater checks the downloaded program's size and SHA-256 again just before starting it, including when it reuses a previously downloaded file.
- The server browser accounts for the time it takes to receive the lobby list before offering a Steam join. The browser and updater also support Windows system proxy settings. HTTPS certificate checks remain enabled.

## How to update

**Already using 2.1.0 or 2.1.1?** Open **Settings → Check for updates → Install**. If MW2 is running, save your changes and close the game and the settings window when you're ready. The one-time installer waits for both to close.

**New installation or older version?** Close MW2, extract the Windows x64 ZIP and run **MW2Control.exe** once. No administrator rights or separate .NET installation are required. Review **Settings** before playing. **Start with Windows** and **Live display changes** are on by default for new installations.

The Windows executable is unsigned. Live display changes support Steam build 25374019 and can carry anti-cheat risk. For the external overlay, use borderless or windowed mode. To restore live values, turn off **Live display changes** and return to stable gameplay before exiting, or restart MW2.

[Report a problem](https://github.com/kannuhbiz/MW2-Control/issues/new) with your app version and what happened. Keep account details, personal configuration files and raw logs out of public reports.
