# Changelog

## 0.16.2 — 2026-12-30

### App

- **A recording is as large as what moves in it.** The quality stays the same all along: a minute of a still full HD screen takes about 4 MB instead of 18, and one of scrolling code 11 instead of 31. The settings and the recording panel show two sizes, for a still screen and for a video.
- **Record in AV1 when your graphics card can.** It makes the smallest files of the three formats, but not every app opens them. The settings offer it only when a card writes it and Windows can open it. An interrupted recording in AV1 comes back, as one in H.264 does.
- **The smaller copy is always in H.264**, which opens anywhere, whatever the recording is in. The share you choose is now the most it should take, so a copy that needs less comes out smaller. A clip of a few seconds may still pass it.
- **Recording at 60 frames a second takes about half the processor time.** The graphics card converts the colors now, and the settings say which card is in use.
- **Dragging through a video shows it as you go.** Small, soft pictures follow the pointer, and the sharp one comes when it rests. They are read after the editor opens, which takes about 6 seconds for a minute of video.
- **The video editor holds about 160 MB with a full HD video open**, instead of 440.

### Fixes

- **A video with sound starts playing at once in the editor.** Each play used to wait about a fifth of a second.

## 0.16.1 — 2026-12-29

### App

- **Cut pieces out of the middle of a video.** In the video editor, the scissors or K mark a piece from the playhead on. Pull its ends to adjust it, or bring it back with a click. An older capta opens a video edited this way without its drawings.
- **An interrupted recording comes back.** When capta stops in the middle of one, it puts the video back together, at once or the next time it opens, and shows its card. About the last half second is lost. Recordings in H.265 cannot come back.
- **The last five recordings are in the tray menu**, with a picture, the length and the size. A click brings the card of one back, to edit, compress, turn into a GIF or drag. The list starts with the recordings made from this version on.
- **The recording panel shows the level of the microphone**, and says when it has heard nothing at all for 5 seconds.
- **Pause and resume a recording with Ctrl+Alt+G.** The Hotkeys tab changes it.
- **Lines, ellipses and blur in the video editor.** The keys , and . and two buttons beside play go one frame back and forward.
- **Compress from the video editor**, with the cut and the drawings in the smaller copy. The tip of the button says about how large it will be.
- **The search in the Captures window finds more**, now that it reads with capta's own reader. Reading 50 captures takes about 15 seconds instead of 2, the newest first.
- **The shadow of the panels is lighter**, and the same at every zoom of the screen. At 200% it was almost twice as dark as at 100%.

### Fixes

- **Showing a file in its folder no longer closes capta.** It could happen when the folder opened in a new window.
- **An update started from the tray menu no longer risks a crash**, nor does a card closed in the middle of a drag.
- **A second press on Stop no longer starts another recording.** It came in while the video was still being finished.
- **Ctrl+A, Ctrl+Backspace and Ctrl+Delete work in the text fields**, such as the search of the Captures window.

## 0.16.0 — 2026-12-25

### App

- **Copy the text makes far fewer mistakes.** capta downloads a reader of its own the first time it opens (9 MB) and reads with it on this computer, in English, Portuguese and the other languages with the same alphabet. Chinese and Japanese, Korean, Russian, Greek, Thai and Arabic are packs of 4 to 10 MB each, in the new Text tab of the settings. Until the reader is there, or without internet, Windows goes on reading as before.
- **See the text before copying it.** The capture stays open while capta reads, and a card beside the area shows what it read, to copy it or pick another area. Ctrl+C before the answer closes the capture and copies the text when it is ready.
- **Search for personal data only when you want to.** With Pixelate in hand, "Find details" looks for CPF numbers, phones, cards and e-mails in the area and says what it found, or that it found nothing. It used to read the area each time Pixelate was taken. Two readers look at it now, so it misses less, but still check before you send.
- **Code comes out closer to what is on the screen**: quotes, backticks and capital letters that Windows mistook are told by their shape.
- **Every window was redone, in the same grays as the bar of a capture.** Behind the picture, the editors are a little lighter, so a black video or a dark capture shows where it ends.
- **The magnifier under the pointer has a crosshair**, and shows the color beside its code, with the position below it.
- **The buttons of a pin stand outside the picture**, above it or below when there is no room, so they no longer cover it.
- **The area has new grips**: a dot at each corner and a bar on each side.
- **A click away from a text only ends it.** It used to start another text there. The next click places one, and Ctrl + click places it at once.
- **Closing a pin, an editor or an edited video with something unsaved offers "Save and close".** A long capture that was never copied or saved asks too, and so do deleting a recording and discarding a long capture.
- **A deleted capture can be brought back.** The Captures window offers Undo for 6 seconds, and the file goes to the Recycle Bin only after that. The search there also looks at file names.
- **Get the whole capture back.** After a crop or a strip taken out, the menus of a pin have "Back to the whole capture" while the pin is open.
- **Pins are kept in the Captures window** while "Keep copies" is on, and one says "Pinned to the screen" when it opens.
- **The editors say what to do.** They end with a "Done" button, duplicate a drawing with a click or Ctrl+D, and tell what to press in each panel. "Reset" shows only when something changed, and the panels of J and K have it too.
- **Recent captures in the tray menu have thumbnails.** A click copies one again and shows its card, and a click on the picture of the card opens it to draw.
- **A click on the red tray icon stops the recording and saves it.** The menu says so too, and opens the videos folder.
- **The recording panel shows about how many MB a minute each choice takes** and whether the microphone is on. The card shown at the end stays for 15 seconds.
- **The long capture begins with a Start button**, going down, up or by hand, and says when the page stops.
- **Copy, GIF and Save in the video editor show their progress on the button you clicked**, where a click cancels. At the end capta says the name of the file and opens its folder.
- **The video editor has any color too.** The eighth circle opens the same panel as in a capture: mix the color, type its code or take it from the picture. The last one is shared with the captures.
- **The settings say what each choice does.** Turning off the kept copies or drawings asks first, and says how many copies go to the Recycle Bin.
- **A hotkey that cannot be used says why**: another program, another capta hotkey or the Snipping Tool, with a button to the Windows setting. Delete leaves an action with no hotkey.
- **An update says it is downloading, and why it failed**, in the About tab.
- **The licenses of the libraries and reading models come with capta**, in a `licenses` folder beside it when you use the installer.

### Speed

- **The background's sliders, the space between joined captures and large effects follow the mouse more closely.** Measured on the same computer: on a full HD capture, each step of the margin takes 44 ms instead of 61, and on a 4K one, each move of a large magnifier 46 instead of 112 and of a large pixelate 12 instead of 49.

### Fixes

- **Hiding something in a video hides it from start to end.** Pixelate used to last 3 seconds.
- **The tray icon stays red during a recording** when the scale changes or Explorer restarts.
- **A finished recording is no longer lost when Windows refuses its name**, as when an antivirus or a synced folder holds the file. capta tries again for a second, then saves it beside with "(2)". A write that fails in the middle keeps what was recorded before it.
- **An update waits for unsaved drawings and recordings.** What was started during the download used to close without a word.
- **Kept copies stay when the list of captures is lost.** The next copy used to delete all the others.
- **The tray menu has the right size after a monitor with another scale is taken away.**
- **Undoing a joined capture or a strip while an edge of the area is held no longer closes capta** at the next Shift + arrow. A second press in the middle of a drag in the video editor could do the same.

## 0.15.2 — 2026-12-24

### App

- **Join captures into one image.** J in a pinned or long capture opens a panel with the last ones, to put side by side, one below the other or in a grid, with the space you choose between them. Ctrl+V adds a copied picture, and each capture can still be moved or taken out.
- **Take a strip out of a capture.** K marks a strip across the whole picture, which sticks to the blocks of the page, and closes the gap once it is out. Drag the mark to move it, and leave the seam clean, torn or dashed. Undo brings the strip back, but only until the editor closes.
- **Every hotkey already in use is named when capta starts**, not only the one that captures an area. A click on the notification opens the Hotkeys tab, which marks each one until it is free again.

### Speed

- **Blurs and magnifiers follow the mouse more closely.** On a full HD capture, each move of a large blur takes 12 ms instead of 50, and of a magnifier 28 instead of 78.

### Fixes

- **The installer no longer closes capta over unsaved drawings.** It asks capta to leave and waits for it, and so does the uninstaller.
- **Installing over a copy no longer turns "Start with Windows" back on**, and Installed apps shows the version capta updated itself to.
- **Closing a pin while its menu is open no longer risks a crash**, nor does pressing its pencil.
- **Ctrl+Z no longer stops on a choice that changed nothing**, like picking again the color a drawing already has. The same goes for the video editor.
- **A recording cut short by a crash no longer leaves its unfinished file forever.** The next recording deletes the ones older than a day in its folder.

## 0.15.1 — 2026-12-23

### App

- **Text on a capture can be edited anywhere.** Click between two letters to put the caret there. Arrows, Home, End and Delete work, Shift marks, a double click marks a word and a third click marks it all. Ctrl+V pastes, and Ctrl+C copies only what is marked, or the capture when nothing is.
- **A long text wraps by itself** before the edge of the area, and the grip on its right side changes the width. Drag the dashed border to move the text and keep typing.
- **Outline the letters** with the new button beside the text background, to read them over a photo without covering it.
- **Emoji show in color.** Skin tones, families and flags are not put together yet: a flag comes out as its two letters.
- **Magnify a detail beside it.** Z draws a round or rectangular glass with the part of the capture you pick, at the zoom you choose. What was pixelated stays pixelated in the glass.

### Fixes

- **The bar shows the thickness of the drawing you pick.** It kept showing the one used last. On a screen with zoom, a size chosen for a drawing already made now matches that of a new one.
- **Ctrl+Z while typing takes back a word**, not the whole text, and Ctrl+arrow no longer moves the area.

## 0.15.0 — 2026-12-23

### App

- **Updates install by themselves.** "Download and install updates automatically" is on by default now, and this version turns it on also where it was off. It waits until no capta window is open and checks the signature first. Turn it off in the About tab of the settings and it stays off.
- **Make a GIF of a recording.** The card shown after a recording and the video editor have a GIF button, for up to 1 minute. The GIF has 15 frames a second, is up to 960 px wide and has no sound. It keeps the cut and the drawings of the edit, and the file is copied, ready to paste.
- **Read a QR code on the screen.** Pick an area with a code in it and a line under the code shows what it holds: a link to open or copy, a Pix with its payee and value, or plain text. A link that looks like another site gets a warning. capta looks nothing up, so a link with no warning can still be a bad one.
- **Put a background behind a pinned or long capture.** D opens a panel with colors, gradients and your own colors, plus the margin, round corners, shadow and format (16:9, 1:1 or 4:5).
- **Draw in any color.** The eighth circle beside the seven colors opens a panel to mix one, type its code or take it from the capture with an eyedropper. Each tool keeps its own.

### Fixes

- **HDR screens come out in the right colors.** A window drawing in HDR came out washed out in a capture, and a recording fell to 30 frames a second. The long capture still washes out such a window.
- **The toolbar follows the monitor of the area**, in its size and place. It used to take the size of the main monitor, and it vanished when the whole of a shorter screen was captured.
- **A long capture no longer repeats lines** when a shot is taken while the page is still moving.
- **A drawing made at the end of the cut shows in the edited video.** It used to start where the video stops, so the saved file never had it.
- **A pointer made larger in Windows shows at that size** in captures and recordings.
- **Uninstalling also deletes the captures kept without their drawings**, where what pixelate hides can still be read, and the edits of videos.
- **G in the editor of a long capture does nothing now.** It used to start a recording and drop the capture.
- **capta.exe no longer needs VCRUNTIME140.dll**, which some computers do not have.

## 0.14.0 — 2026-12-22

### App

- **Edit a recording before sending it.** The pencil on the card shown after a recording opens an editor that cuts the start and the end, draws over the video (pen, arrow, rectangle, highlighter, text, numbered steps, pixelate), sets when each drawing shows and can take the sound out. It saves a second file ending in "(edited)", so the recording itself never changes. It cannot cut a piece out of the middle or join videos yet.
- **Open an edited video again and go on.** "Edit a video…" in the tray menu opens any MP4. One saved by the editor comes back with its cut and its drawings, as long as the original recording is still where it was.
- **Recordings have sound.** The computer sound is on by default and the microphone is off, each with a button on the panel. With both on, Windows takes out of the microphone what the speakers play.
- **Ctrl+Shift+G records from anywhere.** It opens the screen to pick an area, starts after a 3-second count, and stops the recording when pressed again. Like the other hotkeys, it can be changed in the settings.
- **Choose 15, 30 or 60 frames a second and the quality on the recording panel.** Sharp writes areas of up to 1280×720 at twice the width and height, which keeps small colored text readable.
- **Clicks can show in the video** as a yellow circle on the pointer. It is off by default, and its button is on the panel.
- **The recording panel holds still.** Record, the count and Stop share one spot, and the sound, microphone and clicks stay in sight while recording. The trash turns into an X with a check beside it, and only the check deletes, so a double click no longer throws a recording away.
- **Change the drawings of a capture later.** A capture saved or copied with drawings opens again from the Captures window, or from its file, with each drawing still separate. The picture without them stays on your computer and never goes inside the file, so what was pixelated cannot be uncovered by whoever receives it. "Keep the drawings" in the settings turns this off.

### Speed

- **60 frames a second holds in full HD.** The graphics card copies the screen now, and no frame was missed in 6 seconds at 1920×1080. Without it, as in a virtual machine, a recording goes at 30 at most.
- **A recording gives its memory back.** It runs in a process of its own, so the 150 MB or so it takes are gone once its last window closes.

### Fixes

- **The smaller copy of a recording no longer comes out slanted** when the width of the area is not a multiple of 16.
- **Quitting, updating or shutting Windows down in the middle of a recording saves the video first**, and opening a newer capta no longer ends it.

## 0.13.0 — 2026-12-21

### App

- **Shift draws straight.** The pen and the highlighter keep to 0°, 45° or 90° while Shift is held, with a guide and the angle beside it.
- **Arrows bend and take a second head.** A picked arrow has a handle in the middle that curves it, and the second row adds a head at the other end.
- **Rectangles and ellipses take a fill** in their own color, and rectangles can have round corners.
- **A numbered step can point.** Drag while placing it, or pull the orange dot on its edge, to give it a pointer; drop the pointer back on the number to take it off.
- **The highlighter shows on dark screens.** It multiplies its color over a light background and lightens a dark one, so the text under it stays readable either way. Its ends are round, with square ends as an option.
- **The trash in the toolbar is red only under the pointer**, so it no longer reads as one more color.

## 0.12.0 — 2026-12-20

### App

- **Record the area as an MP4 video**, with the button beside the scrolling capture or G. The screen thaws, Record starts it after "Iniciando…", and Stop saves it to `Videos\Screen Recordings` and copies the file. The panel pauses and resumes, locks the area, hides into a clock, stops and discards; the area moves by its border during the recording, and the tray icon is red while it runs.
- **Shrink a recording to send.** After Stop, a card in the corner offers a smaller copy beside the original, at the same resolution, aiming at 50% of its size (10% to 90% in the Recording settings), with progress and Cancel. Copy smaller and Copy original switch which file is copied.
- **The scrolling capture turns the page up or down.** Automático keeps turning until Parar; Manual leaves the wheel to you, either way, and a fast spin no longer skips a part. A column beside the area shows everything taken so far.
- **The ▾ beside the area's size sets an exact size or a ratio** (1:1, 4:3, 16:9, 21:9, which dragging then keeps), or picks 1280 × 720, 1920 × 1080, 1080 × 1080 or 800 × 600. The lock beside it holds the area so a drawing can start right on its edge.
- **Hold Ctrl while dragging the area** and each side within 6 pixels of a box or window edge sticks to it.
- **Pin an image you copied from any app, or an image file**, from the tray menu. Ctrl+V on a pin pins the copied image too.
- **Copy a pin with a frame**: 48 clear pixels around it, rounded corners and a soft shadow, from its right-click or ⋯ menu.

### Speed

- **Dragging a group of drawings stays smooth**, as each drawing's outline hides while the group moves.

## 0.11.0 — 2026-12-19

### App

- **Element detection finds buttons and cards barely apart from their background**, such as a #1e1e1e card on #181818, by the faint step along their sides. A button holding only text and icons lights before its label, and the wheel turned back reaches the label. Finding them takes about 17% less processor time than before, but on a screen full of photos the area can light up to 7 ms later.
- **Blur (B) softens the part you mark.** It sits beside pixelate and spotlight, its three sizes blur with a radius of 4, 8 and 16 pixels, and nothing outside the marked part bleeds into it. A picked pixelate, blur or spotlight shows all three, and a click turns it into another over the same area. Hiding an e-mail or a phone number still uses pixelate, as a blur can leave large text readable.
- **The buttons in a pin's corner show what they do.** Held under the pointer for half a second, each shows its name and key below it, as the capture bar does; on a pin too short for that, beside the corner.
- **⋯ in a pin's corner opens its menu under the button**, instead of wherever the pointer was.
- **The select tool (V) picks several drawings with a box.** The box takes every drawing it touches and Shift+click adds or drops one. The group moves, takes a color or a size, is nudged with the arrows and deleted together, each change one undo step. Ctrl+A picks them all, Ctrl+D duplicates, Tab goes to the next one and Ctrl+] and Ctrl+[ bring a drawing forward or send it back.
- **A picked drawing and its handles are orange.** Blue stays for the capture area and detected elements, so a picked drawing no longer looks like a second area.
- **Detected elements show a blue dashed outline with a faint blue fill**, and so does the element measured with Alt.

### Updates

- **Updates can install on their own.** "Baixar e instalar atualizações automaticamente", off by default, installs what the daily check finds once no window of capta is open. The new version says it was updated when it opens.

### Fixes

- **Dragging a drawing fast stays smooth.** A paint used to take up to 31 ms and wait up to 99 ms behind the mouse's moves.
- **A drawing being moved no longer half vanishes** when the right button or Esc comes in the middle of the drag.
- **Closing with drawings takes two clicks again**, not three, when the second comes quickly.

## 0.10.2 — 2026-12-18

### Updates

- **Opening a newer capta while an older one runs replaces it.** The older one closes and the newer one takes its place, unless the older one holds unsaved drawings (it shows their warning and stays) or is in the middle of a capture. Copies up to 0.10.1 cannot be asked, so they are only closed when no pin, editor or capture is open; otherwise, as before, the newer one starts a capture in them.
- **A new version no longer pops up a Windows notification.** The tray menu already offers "Atualizar para a versão …" and the settings already say whether capta is up to date, so the notification only repeated them.

### Speed

- **Copying the text no longer freezes the pin or the editor while it reads.** The window keeps answering, and a read that takes a moment shows a light sheen passing over the picture until the text is on the clipboard; a quick one shows only "Texto copiado".
- **Copying no longer stalls while the kept copy is written.** The copy's PNG, which can take more than a second for a 4K screen, is now written in the background.
- **Long pen and marker strokes stay smooth.** Each move redraws only the part of the stroke near the pointer instead of the whole stroke, about eight times faster on a 2,000-point scribble.

### Fixes

- **Quitting from the tray or installing an update no longer throws away drawings that were never saved.** Each pin or editor holding them comes forward with the same warning as its X, and capta stays open until they are saved or closed. Before, they vanished with the app.
- **Shutting down or signing out of Windows waits for drawings that were never saved.** Each pin or editor holding them comes forward with its warning, and Windows lists capta among the apps holding it back, saying there are unsaved drawings; "Shut down anyway" still closes them.
- **A save that fails while writing over a file keeps the file that was there.** The picture is written beside it first and takes its place only once whole, so a full disk or a dropped network folder no longer leaves an empty file behind.

## 0.10.1 — 2026-12-18

### App

- **A thin line parts the colors, the thicknesses and the other choices** in the editors' tool column, as one already parted the tools from the colors.
- **A double click on a pin maximizes it**, ready to draw on, instead of closing it. The X, Esc and Close in the menu still close it.
- **Leaving a maximized pin being drawn on brings back the plain pin** in its place. The X there used to leave a maximized pin that looked the same, and the next click on the X closed it.
- **Copy, copy the text and save show a green check on their button** for a moment, in the editors beside "Copiada" or "Salva em". In a plain pin the copy button in its corner shows it, so a copy there no longer goes by with nothing on the screen.

## 0.10.0 — 2026-12-18

### App

- **A long capture has its tools in a column on the left** and copy, save, pin and copy the text in its title bar, as icons beside the zoom, each with a tip. The floating bar at the bottom is gone, so it no longer covers the end of the page. Each tool shows its color in a dot, and the colors and thicknesses of the tool in hand sit under the tools. The "Ajustar" button is gone too: a click on 100% fits the page to the window, and a click on any other percentage goes back to 100%.
- **A pin being drawn on has the same column of tools**, at its left, instead of the bar under the picture. Copy, save and copy the text sit in its title bar, beside the pencil. The picture stays where it was on the screen, with some room around it to draw in.
- **The picture in both editors casts a shadow on the gray desk** instead of a blue outline with grips. Dragging its edges still crops it, and a smaller area shows its outline as before. The title bar is 4 px taller and its icon sits over the tool column.
- **The editors crop again.** The long capture shows its grips over the shadow, so it is clear its edges crop, and the pin being drawn on crops from its edges too. Turning the pencil off, or Enter, leaves a new pin of the cropped area, in the same place, with the drawings part of the picture. With no tool in hand, dragging inside the cropped area moves it.
- **The long capture stays open** after copying, saving or copying the text, as the pin being drawn on already did.
- **Saving again writes over the same file.** In a pin or an editor the first save picks the file as before; the next ones, also after the pencil or a crop, write over it, and the recent captures keep one entry for it.
- **The pencil opens with no tool in hand**, as the long capture does, instead of the last tool used.
- **A pin is only the picture**, with no title bar, so it lines up with the screen under it. With the pointer over it, draw, copy and ⋯, then minimize and close, show in a small translucent pill in its top right corner. ⋯ opens the size and zoom, a row of −, Ajustar and + that keeps the menu open, save, copy the text and maximize. A pin of a single line of text is at least 46 px tall, so these buttons fit.
- **The X in a pin being drawn on goes back to the pin** with the drawings, as Esc does. Only the X in the corner of the plain pin closes it.
- **Drawings just saved close with no warning**, in a pin and in the long capture, until something changes.
- **Drawing on a pin opens in the middle of its screen**, also from the card shown after copying, and the pin goes back to where it was afterwards.
- **Copy, save and copy the text in the editors say so** under the picture for a moment: "Copiada", "Salva em" with the file's name, "Texto copiado". The Windows notification is no longer shown for them.
- **Pulling a pin's edge zooms it**, as Ctrl + wheel does, and the picture keeps its proportions instead of leaving gray room around it. A long page pulled at its top or bottom shows more of the page, and pulled at a side zooms.
- **The editors have a light theme.** With Windows in light mode the title bar, the tool column and the map are light gray and the desk is #E3E5E9; in dark mode the desk is a little darker (#2B2D31) so the picture stands out. The chosen tool is a soft blue, the zoom sits in a pill, and "Salva em" and the other notices are pills with a check mark.
- **One look for the floating parts.** The area toolbar is rounder (14 px corners, round buttons). The card after copying floats 12 px from the corner with rounded corners, the picture in a well and a thin ring around the X that empties as it closes. The scrolling panel is a pill that follows the theme. Menus have softer edges and round highlights, and − Ajustar + are pills.
- **Settings, Capturas and the first window** use a soft blue pill for the chosen tab, round segments and buttons, the same blue for switches in both themes, keys that look like keys, and the actions of a capture in a pill over its corner.

## 0.9.4 — 2026-12-17

### App

- **Undo brings back the area**: Ctrl+Z and Ctrl+Y walk through the areas chosen as well as the drawings, in the order they were made. An area moved, resized, taken away with the right button or brought back with U returns on undo.
- **Arrow keys and wheel turns in a row are undone in one step**. Moving a drawing or the area with the arrows used to take one Ctrl+Z per press, and changing a drawing's thickness with the wheel one per notch.

### Fixes

- **A long capture no longer stops near the top of a page with repeated lines**, such as a chat with the same message many times. It now reads the page on every turn of the wheel, and scrolls about 25% faster.
- **Save on the card shown after copying no longer closes capta**.
- **Every Ctrl+Z undoes something**: a click on a drawing or one of its ends that did not move it, or an arrow key against the edge, left a step that changed nothing.

## 0.9.3 — 2026-12-17

### App

- **Copying the text of code or a terminal keeps how it looks on the screen**: each line number stays beside its line, each level of indentation is a tab and blank lines stay. Lone braces, `||` and `->`, which used to go missing or come out wrong, are now read most of the time. Common text is copied as before.
- **Pins and long captures can be resized by any edge or corner**. The picture keeps its size in the middle and the window opens space around it; a window smaller than the picture scrolls. Pulling a corner of a pin used to zoom it: zoom now comes only from the buttons and the wheel, and a click on the percentage brings the window back around the picture.
- **Draw outside the picture**: with the pencil on a pin, or on a whole long capture, an arrow can start in the space around it. The picture grows to take in what was drawn, in the color of its own edge, and goes like that to the copy, the file and the pin. Undo the drawing and it shrinks back.
- **The scroll bars of pins and long captures can be dragged**, across too, with or without the pencil. While drawing they were only a picture, and a drag on them drew over the page. A wheel that tilts and a sideways swipe on the touchpad scroll across.

### Fixes

- **Hiding data on the whole screen finds the CPF numbers it was missing**. In a wide area Windows often reads the dash of a CPF as a space, and capta passed over the number: with small text, sometimes every CPF on the screen. A CPF or phone number that Windows splits in two is found too.

## 0.9.2 — 2026-12-16

### App

- **A right click lets go of one thing at a time**: first the picked drawing or the tool in hand, then the area. It used to clear the area and its toolbar at once.

### Fixes

- **Dragging from the margin around a long capture no longer closes capta**: an area started between the title and the page took every open window with it, and so could C with the magnifier on and the pointer off the page.
- **Color, size and background work on the text being typed**, also when an old text is opened again. The click used to end the typing first and then change the tool in hand, or even drop the chosen area.
- **Hidden data can no longer be read back**: each detail is covered by one flat block of a single color. The mosaic kept enough of small text to work out a CPF number from its blocks. A mosaic you draw yourself is still a mosaic: don't count on it over small text. Pictures already sent keep the old mosaic.
- **A card number right after a year is hidden whole**. Its last four digits used to stay out.
- **A long capture goes on over blank parts of the page**. It ended early, or asked for the mouse wheel, when a gap filled most of the area.
- **"Delete all" asks before it deletes**: a double click, or Enter held down, answered the question before anyone could read it. It also asks again when the captures in view change in between.
- **A copy brought back from the Recycle Bin stays**. The next copy used to delete it for good.
- **A copy the clipboard refused is not lost**: with "Keep copies" on, it goes to the recent captures and can be copied again from there.
- **Enter in the file name field presses nothing else**. It used to press the last switch reached with Tab.
- **Settings changed in two windows at once no longer undo each other**: the first window and the settings each wrote back everything they had read when they opened.
- **The "already in use" warning of a hotkey goes away with ↺**, and opening the Captures window again leaves it maximized.
- **A failed check no longer hides an update already found**.
- **Less work in the background**: turning the pencil off while the text was being read left a pin waking up 33 times a second, and a screen with hundreds of thumbnails started a thread for each.
- **AltGr no longer counts as Ctrl**: AltGr + C while typing copied the capture and closed it.
- **Holding an arrow key with Pixelate in hand** reads the text of the area once it stops, not once per step.

## 0.9.1 — 2026-12-16

### App

- **See all captures from the settings**: a button in the Capture tab opens the window with the last 50, which only opened from a submenu of the tray menu.
- **A narrower toolbar**: the text's background is one button with an icon instead of two with words, which had made the whole bar wider and left empty space around the tools.

### Fixes

- **The tray menu stays open while it looks for an update**, and the answer shows in the same entry. It used to close on the click, with nothing to say the search had started.
- **Closing a pin no longer clicks what is under it**: with the pointer over another capture in the Captures window, the X closed the pin and opened that capture.

## 0.9.0 — 2026-12-16

### App

- **One toolbar with no menus**: every tool is a button, and the one in hand shows its colors, sizes and variants in a row below. Arrow and line share a button, and so do rectangle and ellipse, pixelate and spotlight.
- **Each tool keeps its own color and thickness**, also in the next capture. The highlighter starts yellow and the others red.
- **A new color, purple**, between blue and white.
- **Text over a plate**: the text tool can put a plate of the chosen color behind the words, which turn black or white.
- **Hide personal data**: with Pixelate in hand, what looks like an e-mail, a phone, a card or a CPF number gets an outline. A click hides one and a button hides them all. It can miss some, so look before you send.
- **Measure distances**: Alt over a lit element shows its size and the pixels to its neighbors, and a click keeps them as a drawing.
- **A thumbnail after copying**: it stays in the corner for 5 seconds, to drag to a chat or a folder, draw on again, pin or save. It takes the place of the "copied" notification, and a switch in the settings turns it off.
- **A window for the captures**: the last 50 copied or saved, by day, with a search in their text and buttons to copy, draw, pin, show in the folder and delete. It opens from Recent captures in the tray menu and replaces the Recent tab of the settings.
- **A first window**: on a new computer capta shows its hotkey and offers PrtSc, starting with Windows and the language.
- **The tray menu captures the whole screen and the active window** too, with their hotkeys beside them.
- **Enter always copies**. It used to repeat the last of copy, save, pin and copy text.
- **Scrolling captures open in a window of their own**, ready to draw on, with a map of the whole page on the right. The window can be moved, minimized and maximized, and several can be open at once.
- **Pins have a title bar** with the name, the size and the zoom, and a button in the taskbar. Copy, copy the text and save are in the right-click menu.
- **Draw on a pin**: its pencil opens the toolbar under the picture without moving it. Maximizing the pin turns the pencil on.
- **Zoom up to 400%** with Ctrl and the wheel, in pins and scrolling captures. At 100, 200, 300 and 400% every pixel stays sharp.
- **A warning before dropping drawings**: Esc, the X or a right click asks once before closing a capture or a pin with drawings. An area capture that loses the focus still closes without asking.
- **A recent capture opens as a pin** when clicked.
- **Settings**: two new tabs, Capture and About, which has the version, what is new and where this copy of capta is. The Hotkeys tab lists the drawing and capture keys. The Formats tab is gone: the file format is in Saving, next to buttons that put the date and the time in the file name, and the copied color's format is under the magnifier's switch.
- **Detect elements lights whole pictures**, such as a video's thumbnail, instead of pieces of them.

### Fixes

- **Opening an older copy no longer brings the old version back**: an update only replaced the `capta.exe` that was running, so another one, such as a second download, stayed behind. From this version on, an older copy switches to the updated one when it is opened, after checking its signature.
- **Memory goes back to Windows after each capture**: with Detect elements on, it grew with every capture, from 1.7 to 10.5 MB after 26 of them.

## 0.8.3 — 2026-12-14

### App

- **Detect elements reads the screen itself**: it finds boxes, lines of text and the groups between them in the frozen screen instead of asking each app through the accessibility API, so it also lights parts of apps that never described them. It is on for everyone, also where the old version was turned off, and is no longer marked experimental.
- **The wheel climbs from an element to the ones around it**, up to the window, and back down. It changes thickness only on a picked shape or the text being typed.
- **A new selection**: a thin blue line with round grips at the corners and the middle of each edge. A window or element under the pointer gets a thin white dashed line, and the screen outside the selection is darker.
- **Copies join the recents**: copied captures are kept as PNG files and share the list of 5 recent captures with saved ones. A switch in the Recent tab of the settings turns this off.
- **Check for updates now**, from the tray menu or the settings.
- **Reset a setting**: a ↺ beside a field that differs from its default brings the default back.
- **The magnifier starts off** on a new install. Turn it on in the settings.

## 0.8.2 — 2026-12-14

### App

- **An installer**: `capta-setup.exe` installs capta for the current user, without administrator rights, adds it to the Start menu and can start it with Windows. `capta.exe` stays available as a single file.
- **Toolbar buttons and their menu arrows light up together**: pointing at a tool, a shape, the effects or Copy, or at the arrow beside it, lights both as two pieces 1 px apart. An open menu lights only its arrow.
- **A lighter icon**: the same flower on a brighter blue square, with paler petals and white where they overlap, so it stands out more in a dark taskbar.

## 0.8.1 — 2026-12-14

### App

- **Menus drawn by capta**: the tray menu and the pinned capture's menu have larger text, taller rows, a rounded gray highlight without the white outline that came with the keyboard, shortcuts in gray and capta's own submenu arrow, in the light and dark themes.
- **New default hotkeys**: Ctrl+Shift+S captures an area, Ctrl+Shift+A the whole monitor and Ctrl+Shift+W the active window, since Windows 11 gives PrtSc to the Snipping Tool. Anyone who already captured with capta keeps PrtSc, Shift+PrtSc and Alt+PrtSc, and any hotkey can still be changed in the settings.
- **A new look for the settings**: each section groups its rows under a label in rounded cards with dividers, the switches, the chosen section's bar and the quality slider take the blue of the icon, the chosen option of a segmented choice turns neutral gray, the sidebar has its own shade with the version at its foot, and the magnifier's color example shows a swatch of the color.

## 0.8.0 — 2026-12-13

### App

- **A new icon**: a light-blue six-petal flower on a night-blue square, cut like the blades of a camera's aperture, in the tray, on `capta.exe` and in the settings window. The tray countdown shows its digits on the same night blue.

## 0.7.3 — 2026-12-13

### Fixes

- **A double click on a pinned capture's scroll bar turns the page** instead of closing the pin, so two quick clicks no longer lose a scrolling capture.
- **Saved captures reach the recent list with "Notify when saving" off**: the tray menu and the Recent tab of the settings kept only the captures announced.
- **A hotkey another action already uses is refused** in the settings, instead of being saved and leaving the other action without its hotkey.
- **A Save As that fails keeps the capture open** to try again, and leaves no broken file behind.
- **Copy the text reads captures taller than 10 000 px**, such as long scrolling captures, in bands; an area wider than Windows reads is refused with a message saying how wide it can be.
- **A capture frees everything when it closes** again: resizing a text left a font behind for each size it went through.
- **Detect elements no longer lights an old rectangle**: an answer that arrived after a capture closed could light the next capture over content that had moved.
- **The size buttons bring back a text or number stretched by its corner**, however far it was stretched.
- **A pinned capture at 25, 33 or 67% zooms with the wheel** instead of scrolling by one row.
- **Pulling a corner of a small pinned capture grows it smoothly** instead of jumping to a much larger zoom.
- **A pinned capture lets go of the mouse** when another window takes it in the middle of a drag, instead of following the pointer.
- **C copies the color the magnifier shows**, also over a darkened area.
- **Opening a text again and leaving it unchanged** no longer adds a step to undo.
- **No outline is left behind** where a picked shape was before it was moved with the arrows or resized with the wheel.
- **The file name preview reads {data} and {hora}** like saving does, and Ctrl+Break shows as "Ctrl + Break" instead of "Ctrl + Scroll Lock".
- **Updates check the version too**: the signature now covers the version announced, so an older signed build can't be offered as a newer one.

## 0.7.2 — 2026-12-12

### Fixes

- **Detect elements follows the mouse again**: while the pointer moves, capta asks for the element under it at most every 125 ms, so the highlight keeps up with the movement instead of waiting for the pointer to stop.
- **Scrolling capture of a low area no longer stops after the first lines**: in an area under 300 px tall the wheel turns slower, in proportion, so each shot still overlaps the one before.

## 0.7.1 — 2026-12-12

### Fixes

- **Detect elements no longer weighs on the browser** while the mouse moves: capta asks for the element under the pointer only once it rests, and stops asking a window that answers slowly. Moving the mouse over a large page took about a third of a core in Chrome and now takes almost none.
- **Detect elements answers sooner**: an element already found lights up again as soon as the pointer comes back over it, and a new one about a tenth of a second after the pointer stops.
- **Moving the mouse in a capture costs less**: the magnifier is drawn once per move instead of up to three times, and the capture repaints at most once per screen refresh, so a 1000 Hz mouse takes about a fifth of a core instead of more than half.

## 0.1.0-0.7.0 — 2026-12-12

The first public version of capta: a small, fast screen capture tool for Windows that waits in the tray. Press PrtSc, pick an area, draw on it, then copy, save or pin it. From this version on, capta updates itself.

### Capture

- **PrtSc freezes every monitor** and lets you pick an area across all of them. Shift+PrtSc takes the whole monitor under the pointer and Alt+PrtSc the active window. The three hotkeys can be changed in the settings, which say when another program already holds one.
- **Click a window to take it whole**: the window under the pointer lights up while you hover, and on the desktop the monitor does.
- **Detect elements**, an experimental option: the button, field or block under the pointer lights up as well as its window, and a click selects just it. Turn it on in the settings.
- **Capture in 3 or 5 seconds** from the tray menu, to catch open menus and tooltips. The tray icon counts down, and a click on it cancels.
- **Scrolling capture**: from the area's menu, capta turns the page under the area and stitches what goes by into one tall image, up to 20 000 px. It opens as a pinned capture, scrolled with the mouse wheel or by dragging its scroll bar.
- **Capture the cursor**, an option in the settings: the pointer is drawn where it was when the screen froze, at its monitor's size.
- **A click on the tray icon** opens a capture, like PrtSc.

### Picking the area

- **Move and resize the area** with the mouse, with the arrows (1 pixel) and Shift+arrows (resize). Its size shows beside it.
- **A magnifier beside the pointer** shows the pixels around it, their position and color: C copies the color as HEX, RGB or HSL, chosen in the Formats tab of the settings, and the magnifier shows it the same way. It can be turned off in the settings.
- **The last 10 areas come back**: U goes back through the areas copied, saved or pinned and Shift+U forward, or every capture can start on the latest.
- **Right click clears the area**, and a second one cancels.

### Drawing

- **Pen, line, arrow, rectangle, ellipse, marker and text**, picked from the toolbar or by letter (P, L, A, R, E, M, T).
- **Pixelate** (X) hides what is under an area, and **spotlight** (S) darkens everything but the areas you drag.
- **Numbered steps** (N): each click places the next number, and deleting one renumbers the rest.
- **Shift keeps shapes true**: square rectangles, round ellipses, and lines and arrows at 45°.
- **Pick a drawn shape** to move, resize, recolor or delete it. Lines and arrows get a handle on each end, the arrows nudge a picked shape (Shift by 10 pixels), and a double click on a text edits it again. Ctrl draws a new shape over a kept one.
- **Six colors and three sizes** in one menu that stays open while you choose; the mouse wheel fine-tunes the size.
- **Undo and redo** with Ctrl+Z and Ctrl+Y.
- **A compact toolbar**: tools that go together share a split button that shows the last one used, each button names itself and its key on hover, and Esc closes a menu, then drops the tool, then cancels.

### Copy, save and pin

- **Copy** (Ctrl+C) puts the image on the clipboard. Enter does what the blue button shows.
- **Save** (Ctrl+S) writes a PNG, or a JPEG with the quality set in the new Formats tab of the settings, to `Pictures\Screenshots`, or asks where to save each capture (on by default). On a zoomed screen, the Formats tab can also shrink what is copied or saved to the size you see (at 150%, 1500 px come out as 1000 px). The folder and the file name, with its date and time tokens, are set in the settings. The notification shows the file in its folder when clicked.
- **Copy the text in the area** (Ctrl+Shift+C), read by Windows' own text recognition in Portuguese or English.
- **Pin the capture on the screen** (F), in a window that stays on top: drag it, resize it from the corners, zoom it with the mouse wheel, copy it again or copy its text, save it, close it with Esc. A large capture opens at a zoom that fits its monitor.

### App

- **A settings window** with a sidebar: general options, hotkeys, saving, and the last five saved captures as thumbnails, each one copied again with a click or shown in its folder.
- **The tray menu** lists the recent captures, the delayed captures, the settings and Quit, with icons.
- **Follows Windows' light or dark mode**: the settings window, the menus and the capture toolbar.
- **In Portuguese or English**: capta opens in Portuguese on a Windows in Portuguese and in English on any other, and the settings change it.
- **Starts with Windows**, from the settings.
- **Light**: idle, capta holds nothing screen-sized, and everything a capture uses is freed when it closes. The overlay repaints only what changed.

### Updates

- **capta updates itself**: once a day it looks for a newer version and offers it in a notification and in the tray menu. A click downloads it, checks its signature, replaces `capta.exe` in its own folder and opens it again. It can be turned off in the settings.