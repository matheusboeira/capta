<p align="center">
  <img src="assets/capta.png" width="128" height="128" alt="capta icon">
</p>

<h1 align="center">capta</h1>

<p align="center">
  A screen capture tool for Windows that waits in the tray.<br>Press Ctrl+Shift+S, pick an area, draw on it, then copy or save.
</p>

<p align="center">
  <a href="https://github.com/matheusboeira/capta/releases/latest"><img src="https://img.shields.io/github/v/release/matheusboeira/capta?label=release&color=3B7BF6" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows-0078D4?logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/made%20with-Rust-B7410E?logo=rust&logoColor=white" alt="Made with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/matheusboeira/capta?color=555" alt="License"></a>
</p>

<p align="center">
  <a href="https://github.com/matheusboeira/capta/releases/latest/download/capta-setup.exe"><b>Download</b></a> · <a href="https://github.com/matheusboeira/capta/releases/latest/download/capta.exe">Portable</a> · <a href="https://matheusboeira.github.io/capta/">Site</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: light)" srcset="assets/screenshot-light.png">
    <source media="(prefers-reduced-motion: reduce)" srcset="assets/screenshot.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/demo-light.gif">
    <img src="assets/demo.gif" alt="A capture from start to end: Ctrl+Shift+S freezes the screen, an area is picked around an order, an arrow and the words Wrong total point at its total, capta finds the e-mail and the card number and hides them, and the picture is copied">
  </picture>
</p>

## Install

Download [`capta-setup.exe`](https://github.com/matheusboeira/capta/releases/latest/download/capta-setup.exe) and run it. It installs for your user only, with no admin rights. If Windows says it doesn't know the publisher, choose More info, then Run anyway.

Prefer a single file? [`capta.exe`](https://github.com/matheusboeira/capta/releases/latest/download/capta.exe) is the same app with no installer. Keep it in a folder of your own, such as `C:\Tools\capta`, not Program Files, since it updates itself in place.

capta waits in the tray. Ctrl+Shift+S or a click on its icon starts a capture, and a right click opens the menu and settings.

To remove it, uninstall it from Installed apps in Windows' Settings. For the single file, turn off "Start with Windows", quit from the tray and delete `capta.exe`. Then delete the folder `%LOCALAPPDATA%\capta`, which holds the kept copies and the captures without their drawings. The settings stay in `HKEY_CURRENT_USER\Software\capta` until you delete that key.

## What it does

**Capture**

- Freezes every monitor, so menus and tooltips hold still while you pick
- Drag an area, click a window, or click a button, picture or line of text to take just that
- Hold Ctrl and the area's sides stick to edges within 6 px. Hold Alt to measure the gaps around an element
- Type an exact size, or keep a ratio such as 16:9 while you drag
- U brings back any of the last 10 areas, and a timer waits 3 or 5 seconds
- A QR code in the area shows what it holds: open or copy a link, copy a Pix code with its payee and value in sight, or copy any other text. A link that shows one site and opens another gets a warning, but capta looks nothing up, so check the address before you open it
- Scrolling capture turns a long page and stitches it into one picture, up to 20 000 px
- Record the area as an MP4 video after a 3-second count, with the computer sound and, if you turn them on, the microphone and a circle on each click. Choose 15, 30 or 60 frames a second and the quality on the recording panel. The file is as large as what moves: a minute of full HD takes about 5 MB with a still screen and up to about 23 MB with a video playing. The settings also have H.265 and AV1, which make smaller files (AV1 only when the graphics card records it). Then make a smaller copy to send, up to about half the size by default and always in H.264, or a GIF of up to 1 minute, with no sound
- Edit the recording before sending it: cut the start, the end or pieces of the middle, draw on it (pen, arrow, line, rectangle, ellipse, highlighter, text, numbered steps, pixelate, blur) and choose when each drawing shows. The keys , and . go back and forward one frame. It is saved as a new file, the original stays, and the smaller copy and the GIF can be made from the edit too. Open that file again from the tray (Edit a video…) to go on changing the edit, as long as the original recording is still in its folder
- The last 5 recordings stay in the tray menu, where a click brings back the card of one. If capta stops in the middle of a recording, the video comes back when it opens again, short of about the last half second. One in H.265 cannot come back

**Draw**

- Pen, line, arrow, rectangle, ellipse, highlighter, text and numbered steps
- Edit a text anywhere, paste into it and write emoji. A long one wraps before the edge of the area, and the letters can have an outline
- Arrows with a head at one or both ends, and a handle in the middle to bend them
- Rectangles and ellipses with an optional fill in their own color, and rectangles with round corners
- Drag a numbered step to give it a pointer
- 7 colors, any other you mix, type or take from the capture, and 3 sizes per tool, kept for the next capture
- Spotlight, pixelate and blur
- Magnify a detail 2, 3 or 4 times beside it. What was pixelated or blurred stays hidden in the glass
- Pixelate has a button that searches the area for what looks like an e-mail, a phone, a card or a CPF number and outlines it, so you can hide each one with a click or all at once. It can miss some, so look before you send
- Select several drawings to move, recolor or delete them together
- Put a color or a gradient behind a pinned or long capture, with a margin, round corners and a shadow
- Join captures in a pinned or long one, side by side, one below the other or in a grid
- Take a strip out of the middle of a pinned or long capture, and the rest closes up

**Keep**

- Copy it, or save a PNG or JPEG to `Pictures\Screenshots`
- Copy the text in the area, after seeing what was read beside it. capta's own reader makes far fewer mistakes than Windows, mostly in code. capta downloads it by itself (9 MB) the first time it opens, and Windows reads until it is there. Chinese, Japanese, Korean, Russian, Greek, Thai and Arabic are extra downloads in the settings. Nothing you capture leaves the computer
- Pin it on top of every window, then zoom up to 400% or draw on it there
- Pin an image from the clipboard or from a file
- Drag the thumbnail that stays in the corner for 5 seconds into a chat or a folder
- Find any of the last 50 captures by day, or by the text inside them
- Open one of them again and change its drawings. The picture without them stays on your computer, never inside the file you send

**The app**

- One `capta.exe` of about 3.7 MB, using about 2 MB of memory while it waits
- Light and dark, in English and Brazilian Portuguese
- Updates itself while no window of it is open, and checks each download's signature first. You can turn it off in the settings

## Shortcuts

| Key                   | Action                                                  |
| --------------------- | ------------------------------------------------------- |
| Ctrl+Shift+S          | Capture an area                                         |
| Ctrl+Shift+A          | Capture the monitor under the pointer                   |
| Ctrl+Shift+W          | Capture the active window                               |
| Ctrl+Shift+G          | Pick an area to record, then start and stop the video   |
| Ctrl+Alt+G            | Pause and resume the recording                          |
| Enter or Ctrl+C       | Copy                                                    |
| Ctrl+S                | Save                                                    |
| Ctrl+Shift+C          | Copy the text in the area                               |
| F                     | Pin on the screen                                       |
| G                     | Record a video                                          |
| P L A R E M T         | Pen, line, arrow, rectangle, ellipse, highlighter, text |
| N                     | Numbered steps                                          |
| S X B                 | Spotlight, pixelate, blur                               |
| Z                     | Magnify a detail                                        |
| V                     | Select drawings                                         |
| D                     | Background of a pinned or long capture                  |
| J                     | Join captures in a pinned or long one                   |
| K                     | Take a strip out of a pinned or long capture            |
| Shift while drawing   | Straight at 0°, 45° or 90°, square or round             |
| Ctrl+Z / Ctrl+Y       | Undo / redo                                             |
| U / Shift+U           | Older / newer of the last 10 areas                      |
| Arrows / Shift+arrows | Move / resize the area by 1 pixel                       |
| Esc                   | Drop the tool, then cancel                              |

Hold the pointer over a button in the bar to see its name and key.

The four Ctrl+Shift hotkeys can be changed in the settings, PrtSc included. On Windows 11, PrtSc opens the Snipping Tool. To let capta take it, turn off Settings > Accessibility > Keyboard > "Use the Print screen key to open screen capture".

## Build

```
cargo build --release
```

You need Rust 1.85 or later and the Windows SDK, from the Visual Studio Build Tools. The app lands in `target/release/capta.exe`. Publishing a version is in [PUBLISHING.md](PUBLISHING.md).

## License

Copyright © 2026 Matheus Boeira Dias

capta is free software under the [GNU General Public License](LICENSE), version 3 or later. The libraries and the reading models it uses keep their own licenses, listed in [licenses](licenses/README.md).
