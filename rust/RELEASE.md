# MW2 Control 2.0.0

[Download for Windows x64](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.0.0/MW2-Control-v2.0.0-win-x64.zip) · [Installation guide](https://github.com/kannuhbiz/MW2-Control/blob/v2.0.0/rust/README.md) · [Checksums](https://github.com/kannuhbiz/MW2-Control/releases/download/v2.0.0/SHA256SUMS.txt)

MW2 Control 2.0 is a native Rust application for **Modern Warfare 2 (2009) Multiplayer on Steam**. The settings window runs separately from the tray watcher, so closing it frees the interface while your saved profile stays ready.

## What's new

- Compact settings across all ten tabs, including the 333 FPS preset, FOV, numeric ping, borderless mode and a customizable overlay.
- A five-lobby MW2 US Dedi server browser. Polling stops when you switch away. Quick Join checks for free seats before opening Steam.
- A single per-user installation with automatic Windows startup. Close the window with **X** to keep watching. Right-click the tray icon and choose **Exit** to quit.
- Automatic live display changes for new installs. Existing opt-outs are preserved. Changes pause when MW2 loses focus or is loading a map.

## Installation

1. Close MW2, save your edits and exit the old C# watcher if it is running.
2. Download and extract the **win-x64 ZIP**. Run **MW2Control.exe** once. No administrator rights or .NET runtime are required.
3. Open **Settings** before playing. **Start with Windows** and **Live display changes** are on by default. You can turn either off immediately.

The executable is unsigned. Live display controls support Steam build 25374019. Third-party game tools can carry anti-cheat risk. For the external overlay, use borderless or windowed mode.

![MW2 Control 2.0 performance settings with sample values](https://raw.githubusercontent.com/kannuhbiz/MW2-Control/v2.0.0/docs/rust-performance.png)

[Report a problem](https://github.com/kannuhbiz/MW2-Control/issues/new) with your app version and what happened. Keep personal configuration files, account details and raw logs out of public reports.
