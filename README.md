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
  <a href="https://github.com/matheusboeira/capta/releases/latest/download/capta-setup.exe"><b>Download</b></a> · <a href="https://github.com/matheusboeira/capta/releases/latest/download/capta.exe">Portable</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="assets/screenshot-light.png">
    <img src="assets/screenshot.png" alt="The capture overlay: an area picked over a window, a box and an arrow on a button, a highlighted line, two numbered steps and the toolbar">
  </picture>
</p>

## Install

Download [`capta-setup.exe`](https://github.com/matheusboeira/capta/releases/latest/download/capta-setup.exe) and run it. It installs capta for your user only, with no administrator rights, adds it to the Start menu and can start it with Windows. Windows may say it doesn't know the publisher: More info, then Run anyway.

Prefer a single file? [`capta.exe`](https://github.com/matheusboeira/capta/releases/latest/download/capta.exe) is the same app without the installer. Put it in a folder of your own, such as `C:\Tools\capta`, not Program Files, since it updates itself in place.

The first time it opens, a small window shows the hotkey and asks whether to use PrtSc, to start with Windows and in which language.

capta sits in the tray. Ctrl+Shift+S or a click on its icon starts a capture, and a right click opens its menu and settings.

To remove it, uninstall it from Installed apps in Windows' Settings, which asks whether to keep its settings. For the single file, turn off "Start with Windows" in its settings, quit from the tray menu and delete `capta.exe`. Its settings stay in `HKEY_CURRENT_USER\Software\capta` until you delete that key.

## What it does

**Capture**

- Freezes every monitor, so open menus and tooltips hold still while you pick
- Drag an area, or click a window to take it whole
- Boxes, pictures and lines of text light up under the pointer too: click to take one, or turn the wheel to climb to what is around it (it can be turned off)
- Hold Ctrl while you drag the area and each side that comes within 6 pixels of a box or window edge sticks to it
- Hold Alt over one of them to see its size and how many pixels it is from its neighbors. A click keeps the measures as a drawing
- A magnifier, turned on in the settings, shows the pixel under the pointer, and C copies its color as HEX, RGB or HSL
- A timer of 3 or 5 seconds, from the tray menu
- A scrolling capture that turns a long page down or up, stitches it into one picture and opens it in a window of its own, ready to draw on, with a map of the whole page to move around. Automático turns the page until you click Parar (or it reaches 20 000 px), even after the page stops moving; Manual leaves the wheel to you, up or down as you like, growing the picture on whichever end you reach: while the pointer is over the area, capta holds each wheel turn and hands it on as fast as the page follows, never more than half the area's height ahead of it, so a fast spin never skips a part, and a part it loses is found again anywhere in the picture. The arrows set Automático's way. Both show, in a 104 px column beside the area, everything taken so far with the newest part outlined, redrawn up to 30 times a second
- U brings back any of the last 10 areas
- The ▾ beside the area's size opens a panel to type an exact width and height, tie them to a ratio (1:1, 4:3, 16:9 or 21:9, which dragging then keeps) or pick 1280 × 720, 1920 × 1080, 1080 × 1080 or 800 × 600. Enter applies, and the size flashes blue for 1.1 s
- The lock beside it holds the area where it is: no moving, resizing or redrawing it by mouse, arrows or U, so a drawing can start right on its edge. Its grips hide until a second click unlocks it
- Record the area as an MP4 video, from the record button beside the scrolling capture or with G: the screen thaws, Record starts it, and Stop saves it to `Videos\Screen Recordings` and copies the file, ready to paste in a chat or a folder
- Move the recording area by its border, before and during the recording; before it starts, its corners also resize it. The panel's icon buttons pause and resume, lock the area, hide the panel into a clock, stop and discard; the panel moves by its grip and fades to 35% after 3 s without the pointer nearby, and a pause leaves no gap in the video
- After Stop, a card in the corner shows the first frame, length and size, with Shrink to send: a smaller copy beside the original, at the same resolution and format, aiming at a share of its size set in the Recording settings (10% to 90%, 50% recommended), copied in its place with progress and Cancel; Copy smaller and Copy original then switch which file is copied, and the original is never changed
- Recording settings: quality Light (15 fps, about 12 MB a minute in Full HD), Normal (30 fps, about 33 MB) or Sharp (30 fps, about 70 MB); MP4 H.264 or H.265 (H.265 falls back to H.264 where Windows has no encoder for it); the graphics card or the processor only; and a folder of its own

**Draw**

- Pen, line, arrow, rectangle, ellipse, highlighter and text, plain or over a plate of its color
- One bar with no menus: pick a tool and its seven colors and three sizes show in a row under it
- Each tool keeps its own color and thickness, also in the next capture: a red arrow and a yellow highlighter stay that way
- Numbered steps that renumber themselves when one is deleted
- Spotlight darkens everything except the parts you mark, pixelate covers what you mark with a mosaic, and blur softens it
- Pick pixelate and what looks like an e-mail, a phone, a card or a CPF number gets an outline: click one to hide it, or hide them all with one button. It can miss some, so look before you send
- Select (V) several drawings at once by dragging a box around them or with Shift+click, then move, recolor, resize or delete them together
- Undo and redo, with Shift for squares, circles and 45° lines

**Keep**

- Copy it, or save a PNG or a JPEG to `Pictures\Screenshots`
- Copy a pin with a frame, from its right-click or ⋯ menu: 48 clear pixels around it, 12 px rounded corners and a soft shadow. Apps that read PNG keep the clear margin, and the others get it on white
- After copying, a thumbnail stays in the corner for 5 seconds: drag it to a chat or a folder, draw on it again, pin it or save it (it can be turned off)
- Copy the text in the area, read by Windows' own text recognition
- Pin an image you copied from any app, or a PNG, JPEG, BMP or GIF from the disk, from the tray menu. Ctrl+V on a pin pins the copied image too
- Pin it on top of every window in a window of its own, the size of the picture: move, zoom or minimize it, copy or save it with a right click, click its pencil to draw on it where it is, or maximize it to draw with more room
- Resize a pin or a scrolling capture by its edges to open space around the picture and draw there too: what you draw outside becomes part of it when you copy, save or pin
- The last 50 captures copied or saved, by day, in a window that also searches the text inside them. The newest 5 are in the tray menu, and the settings also open the window. Copies are kept as PNG files in `%LOCALAPPDATA%\capta\copies` (it can be turned off)

**The app**

- One `capta.exe` of about 1.5 MB, installed or as a single file
- About 2 MB of memory while it waits in the tray
- Light and dark, following Windows, in English and Brazilian Portuguese
- Updates itself and checks each download's signature first (it can be turned off). The tray menu and the settings can also check right away. An opt-in setting installs new versions on its own, waiting until no capta window is open
- Keeps its copies in step: an older `capta.exe` left in another folder switches to the updated one when you open it

## Shortcuts

| Key                    | Action                                                    |
| ---------------------- | --------------------------------------------------------- |
| Ctrl+Shift+S           | Capture an area                                           |
| Ctrl+Shift+A           | Capture the whole monitor under the pointer               |
| Ctrl+Shift+W           | Capture the active window                                 |
| Click                  | Select the lit window or element (desktop: the monitor)   |
| Alt while picking      | Measure the lit element and the gaps around it            |
| Ctrl while dragging    | Stick the area's sides to the box and window edges nearby |
| Enter                  | Copy                                                      |
| Ctrl+C                 | Copy                                                      |
| Ctrl+S                 | Save                                                      |
| Ctrl+Shift+C           | Copy the text in the area                                 |
| F                      | Pin on the screen                                         |
| G                      | Record the area as a video                                |
| Ctrl+V on a pin        | Pin the copied image too                                  |
| Ctrl+Z / Ctrl+Y        | Undo / redo                                               |
| Arrows / Shift+arrows  | Move / resize by 1 pixel                                  |
| Shift while drawing    | Square rectangle, round ellipse, lines and arrows at 45°  |
| Shift+arrows on shape  | Move the picked shape by 10 pixels                        |
| Shift on a line's end  | Keep the dragged end of a picked line or arrow at 45°     |
| P L A R M X T          | Pen, line, arrow, rectangle, highlighter, pixelate, text  |
| E                      | Ellipse                                                   |
| S                      | Spotlight                                                 |
| B                      | Blur                                                      |
| V                      | Select drawings: drag a box, Shift+click to add or drop   |
| Ctrl+A with V          | Select every drawing                                      |
| Ctrl+D with V          | Duplicate the selected drawings                           |
| Tab / Shift+Tab with V | Select the next / previous drawing                        |
| Ctrl+] / Ctrl+[ with V | Bring the selected drawings to the front / send them back |
| N                      | Numbered steps (1, 2, 3...)                               |
| U / Shift+U            | Older / newer of the last 10 areas copied, saved, pinned  |
| C while picking        | Copy the color under the pointer (HEX, RGB or HSL)        |
| Mouse wheel            | Picked shape's thickness; on a lit element, its parent    |
| Ctrl+wheel             | Zoom a pin or a scrolling capture, up to 400%             |
| Shift+wheel            | Scroll that zoomed picture sideways                       |
| Double click a text    | Edit it                                                   |
| Ctrl+drag with a tool  | Draw on top of a shape instead of picking it              |
| Esc                    | Drop the shape or tool, then cancel (asks if you drew)    |
| Right click            | Same as Esc, but clears the area before it cancels        |

The three capture hotkeys can be changed in the settings, PrtSc included. On Windows 11, PrtSc opens the Snipping Tool by default: turn off Settings > Accessibility > Keyboard > "Use the Print screen key to open screen capture" to let capta take it.

## Development

```
cargo build --release
```

Needs Rust 1.85 or later and the Windows SDK (from the Visual Studio Build Tools). The binary is `target/release/capta.exe`. Publishing a version is in [PUBLISHING.md](PUBLISHING.md).

## License

Copyright © 2026 Matheus Boeira Dias

capta is free software: you can redistribute it and modify it under the terms of the [GNU General Public License](LICENSE), version 3 or (at your option) any later version.
