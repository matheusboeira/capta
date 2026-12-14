<p align="center">
  <img src="assets/capta.png" width="128" height="128" alt="capta icon">
</p>

<h1 align="center">capta</h1>

<p align="center">
  A small, fast screen capture tool for Windows, written in Rust.<br>It waits in the tray: press Ctrl+Shift+S, pick an area, draw on it, then copy or save.
</p>

<p align="center">
  <a href="https://github.com/matheusboeira/capta/releases/latest"><img src="https://img.shields.io/github/v/release/matheusboeira/capta?label=release&color=1E3A8A" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows-0078D4?logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?logo=rust&logoColor=white" alt="Made with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/matheusboeira/capta?color=555" alt="License"></a>
</p>

<p align="center">
  <a href="https://github.com/matheusboeira/capta/releases/latest/download/capta.exe"><b>Download capta.exe</b></a> · <a href="CHANGELOG.md">Changelog</a>
</p>

## Features

- Freezes every monitor, then lets you select, move and resize an area, or click a window to take it whole
- A magnifier beside the pointer while you pick the area, with the pixel position and its color: press C to copy it as HEX, RGB or HSL, as chosen in the settings (the magnifier can be turned off there too)
- Capture in 3 or 5 seconds from the tray menu, to catch open menus and tooltips: the tray icon counts down, and a click on it cancels
- The last 5 saved captures, in the tray menu and with thumbnails in the settings window: a click copies the image again, and the settings can also show it in its folder
- Remembers the last 10 areas copied, saved or pinned: U goes back through them and Shift+U forward, with the position beside the size, or every capture starts on the latest
- Pen, line, arrow, rectangle, ellipse, marker and text
- Spotlight: darkens the whole capture except the areas you drag, so the eye goes straight to them
- Numbered steps (1, 2, 3...) for tutorials and bug reports: each click places the next number, and deleting one renumbers the rest
- A compact toolbar: line and arrow, rectangle and ellipse, pixelate and spotlight, and copy, save, pin and copy text share a button that shows the last one used, and one button opens the six colors and three sizes (fine-tuned with the mouse wheel)
- Undo and redo
- Follows Windows' light or dark mode: the settings window, the menus and the toolbar
- Copies to the clipboard or saves a PNG or a JPEG (with its quality set in the settings) to `Pictures\Screenshots`, optionally shrunk to the size you see on a zoomed screen
- Copies the text in the area, read by Windows' own text recognition (it needs a Windows language with text recognition)
- Pins the capture on the screen, in a window that stays on top: drag it, resize it from the corners (keeping its proportions) or zoom it with the mouse wheel, copy it again with Ctrl+C or its text with Ctrl+Shift+C, save it with Ctrl+S, close it with Esc or a double click
- Updates itself: once a day it looks for a newer version and offers it in a notification and in the tray menu; a click downloads it, checks its signature, replaces `capta.exe` in its own folder and opens it again (it can be turned off in the settings)
- Light: nothing screen-sized stays in memory between captures

## Shortcuts

| Key                   | Action                                                   |
| --------------------- | -------------------------------------------------------- |
| Ctrl+Shift+S          | Capture an area                                          |
| Ctrl+Shift+A          | Capture the whole monitor under the pointer              |
| Ctrl+Shift+W          | Capture the active window                                |
| Click a window        | Select the whole window (on the desktop, the monitor)    |
| Enter                 | What the blue button shows (copy until you pick another) |
| Ctrl+C                | Copy                                                     |
| Ctrl+S                | Save                                                     |
| Ctrl+Shift+C          | Copy the text in the area                                |
| F                     | Pin on the screen                                        |
| Ctrl+Z / Ctrl+Y       | Undo / redo                                              |
| Arrows / Shift+arrows | Move / resize by 1 pixel                                 |
| Shift while drawing   | Square rectangle, round ellipse, lines and arrows at 45° |
| Shift+arrows on shape | Move the picked shape by 10 pixels                       |
| Shift on a line's end | Keep the dragged end of a picked line or arrow at 45°    |
| P L A R M X T         | Pen, line, arrow, rectangle, highlighter, pixelate, text |
| E                     | Ellipse                                                  |
| S                     | Spotlight                                                |
| N                     | Numbered steps (1, 2, 3...)                              |
| U / Shift+U           | Older / newer of the last 10 areas copied, saved, pinned |
| C while picking       | Copy the color under the pointer (HEX, RGB or HSL)       |
| Mouse wheel           | Thickness                                                |
| Double click a text   | Edit it                                                  |
| Ctrl+drag with a tool | Draw over a kept shape                                   |
| Esc                   | Close a menu, drop the tool, then cancel                 |
| Right click           | Clear the area, then cancel                              |

The three capture hotkeys can be changed in the settings, PrtSc included. On Windows 11, PrtSc opens the Snipping Tool by default: turn off Settings > Accessibility > Keyboard > "Use the Print screen key to open screen capture" to let capta take it.

## Build

```
cargo build --release
```

Needs Rust 1.85 or later and the Windows SDK (it comes with the Visual Studio Build Tools), whose resource compiler puts the icon into the binary. The binary is `target/release/capta.exe`.

## Publishing a version

Raise `version` in `Cargo.toml`, add its entry to `CHANGELOG.md` and commit, then run `scripts/publish.ps1`: it builds the release, signs `capta.exe` with the key in `%USERPROFILE%\.capta\update-key.bin`, tags the commit `v<version>` and creates its GitHub release with `capta.exe` and `latest.txt`, the manifest the installed copies read through `releases/latest/download/latest.txt`. The release notes are the version's entry in `CHANGELOG.md`, followed by the commits since the previous tag. It needs the GitHub CLI (`gh`) signed in. `scripts/update-keys.ps1` made the signing key once and put its public half in `assets/update-key.pub`: keep a copy of `%USERPROFILE%\.capta\`, since an installed copy takes only updates signed with that key.

## License

Copyright © 2026 Matheus Boeira Dias

capta is free software: you can redistribute it and modify it under the terms of the [GNU General Public License](LICENSE), version 3 or (at your option) any later version.
