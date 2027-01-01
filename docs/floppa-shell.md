# The taskbar without Plasma (branch `fd-shell`, begun 31 December 2026)
Kian: everything ours, in Rust, faster, with less credit to others. But what is fast C++ already and cannot be beaten stays: KWin (docs/parts/wm.md), and anything a measurement says so about.

`packages/floppaos-shell`: one Rust program, no Qt, no QML. It talks Wayland itself (`wire.rs` of the taskbar core), stands on the screen with wlr-layer-shell, draws into shared memory (resvg/tiny-skia, fontdue). Trial: pins, windows, clock, clicks.

## Measured (`tools/desktoplab/shell.sh`, three times each, KWin without a graphics card, 31 December)
| | Memory (PSS) | Processor for the start |
|---|---|---|
| plasmashell with KDE's usual taskbar, menu, tray, wallpaper | 297 to 305 MB | 2080 to 2100 ms |
| one line of text in QML (the least with Qt) | 122 to 124 MB | 150 ms |
| the trial | 12 MB | 20 ms |

Not the same amount of work: the trial has no menu, tray, wallpaper, desktop icons, panels. It will grow. Without a graphics card Mesa's software renderer is part of the first two numbers, on a real PC they are smaller. So: say a number to Kian only from a version that can do everything, measured on his PC.

### The bar in full and the tray (steps 1 and 2), same lab, 31 December
| | Memory (PSS) | Processor for the start |
|---|---|---|
| plasmashell | 300 to 306 MB | 1850 to 1870 ms |
| one line of text in QML | 117 to 122 MB | 130 ms |
| ours with its two cores, no app in the tray | 5 MB | 10 ms or less |

plasmashell also does the start menu, panels, wallpaper and desktop icons in this, ours not yet. So this is no "60 times less" for Kian: what counts is the same comparison after step 5. Wake-ups: ours 2 each second because of the seconds of the clock, plasmashell about 1.
Tried in the small lab (`tools/desktoplab/small`, KWin 5.27): two monitors at 150 %, 47 apps, a group of 20 windows (a list instead of pictures), badge and progress, menus with keys and mouse, tray clicks and menus, dragging, middle click, minimize, cores that are killed (come back within 2 s).
Still open: hiding the bar, sound sign and wheel settings are written or planned but not tried; the token for a tray app was "not-granted" with KWin 5.27 and the pretend mouse, look at it on a real PC; KWin that ends takes the shell with it, so it needs a systemd service that starts it again (step 6). Click on clock and start button do nothing before steps 3 and 5.

### The panels (step 3, first half), 1 January 2027, `tools/desktoplab/small/panels.sh`, KWin 6.8.4 without a graphics card
How: the bar runs the cores of network, sound, Bluetooth, power, drives, media player and clipboard itself (`parts.rs`), draws their signs, and has their menus, middle clicks and wheel. What opens is the QML
that exists, in `panels/` (C++, LayerShellQt), a program that the bar starts at the first click and that ends after a minute with nothing open. Its bridges start `relay/NAME` as their core: that is the bar's
program again, which only passes lines on over a socket in `$XDG_RUNTIME_DIR/floppaos-shell`. So each core runs once. Calendar, list of notifications and the messages on the screen are there as well.
| | |
|---|---|
| bar and all its cores, nothing open, before and after all panels were used | 13 MB, the bar alone 3 MB (PSS) |
| wake-ups of the bar with seconds in the clock | 2 each second |
| first panel opened | 144 MB; 381 MB after all nine were opened one after the other. All of it is free again when the program ends. Mesa's software renderer is in it, a real PC needs less |
| from the click until the panel's program asks for its data, when it was not running | 153 and 186 ms (not until it is drawn) |
Tried: every panel opens, Esc and a click beside it close it, middle click and wheel, a menu, a killed panel program (the bar stays, the next click works), a killed core (the open panel has data again), a message on the screen.
GitHub's PC, run 53124903640, bar with the seven cores (without the service of the notifications, which runs with both) against plasmashell, three times each: 12 MB against 296 to 306 MB, 0 to 10 ms against 1980 to 2100 ms of processor for the start, 66 against 19 to 22 wake-ups in 30 s (seconds of the clock). plasmashell still does more in this: wallpaper, desktop icons, start menu (steps 4 and 5).
Also fixed: one notch of a mouse wheel counted as one and a half.

The signs of the keyboard layout (a click takes the next one) and of the microphone (only while a program listens; a click mutes) are there too; the keyboard's with two layouts was only tested in the unit test.

Missing in step 3: how loud the microphone is, in its sign; the flag of the keyboard layout; Meta+V and the other keys of the clipboard (were registered by the panel: belongs to the bar, step 6); options of the signs in their menus (percent of the battery, number of
Bluetooth devices, which drives); "Keep open" of the calendar does not survive a click beside it; the volume bar on the screen after the wheel (Plasma drew it, step 6); messages next to the bell on the chosen monitor (now: first monitor, lower right, or the corner from the settings);
"Do not disturb in full screen" (needs the windows; the core of the taskbar knows them). Not seen here, no such hardware: real Wi-Fi, Bluetooth, drives, batteries. No package yet: nobody gets this with an update.

### The desktop (step 4), 1 January 2027
How: a background surface on each monitor (wlr-layer-shell, `desk.rs`). The wallpaper is drawn once by a process of its own (`picture.rs`), goes to KWin and is gone from our memory. The icons are a second surface on top, only as big as the part with icons;
the frame of the mouse is five surfaces of one colour, so nothing is drawn for it. Which files there are and where they lie says the core of `floppaos-desktop`, as before. Settings and places are taken over from Plasma and kept in `~/.config/floppaos/desktop.json`.
- Works: selecting (mouse, frame, Ctrl, Shift, arrows), dragging (own cells, other monitor, into folders, onto starters and the trash, from and to other programs), cut, copy, paste with other programs, new folder and file (templates too), rename in place with the user's keyboard layout and dead keys (`keys.rs`, libxkbcommon), trash, undo, delete for good after a question, open and "Open with", a question before unknown programs are run, sorting, sizes, small pictures of files (the folder that all programs share), long names as a hint, wallpaper as colour or picture with every way to fill.
- File work is ours (`work.rs`): nothing is ever replaced. KDE's `kioclient` does what needs a question or takes long (a name that is taken, big files, another disk) and the window "Properties".
- The living desktop (`living.rs`): all five looks and all settings, without QML and without KDE's sensor service. The graphics card's numbers say `usage a` (new letter, NVIDIA's library or sysfs). Rests behind a full screen or maximized window.
- Numbers of the small lab (KWin 5.27, one monitor, with icons and picture): 9 to 14 MB for taskbar, wallpaper and icons, 17 MB with the living desktop, which needs 3 ms of processor each second.

Missing in step 4: widgets of Plasma on the desktop (there will be none), slide show of wallpapers (shows the first), AVIF and JPEG XL as wallpaper, KDE's extra entries in the menu of files (compress and so on), texts and pictures dropped from a browser (only files), typing to find an icon, screen readers. The digits of the living desktop change without rolling, "wander" jumps without fading. Changing the wallpaper in System Settings is only seen after a restart (belongs to step 6, D-Bus names of plasmashell). Not seen here: a real graphics card's numbers, `kioclient` at work.

### The start menu (step 5), 1 January 2027
Drawn by the shell (`start.rs`), with the core of `floppaos-startmenu` as it is: search, pins (also dragged), all apps in groups, recent files, right click, keys, the buttons of the session. Opens at once, no Qt. Pins and what was used are the same as in the menu under Plasma (`start.json`).
Missing: the Windows key (step 6, a shortcut of KWin), screen readers, names in full as a hint. Lock, sleep and the questions before restart and shut down are still KDE's (step 6).

## Order
Never on a PC as the only taskbar before step 6. Each step is measured again; one that brings nothing is not built.
1. The bar in full: all of `floppaos-tasks` (badges, sound, groups, previews, menu, drag, keys), several monitors, scaling, hiding, all settings of the page Taskbar. The cores stay as they are.
2. Tray icons and their menus (core of `floppaos-tray` is there).
3. The panels (network, sound, Bluetooth, power, clock, clipboard, drives, notifications): their cores stay. First step: the QML that exists, in a program that starts when one is opened and ends some time after; so Qt costs nothing while nothing is open. Then drawn by us, the most used first.
4. Wallpaper, desktop icons, living desktop (done, see above).
5. Start menu and its search (done, see above).
6. Lock screen, shortcuts and D-Bus names that others expect from plasmashell; change-over and way back with `floppaos-desktop-switch`.

Credits: Rust libraries (MIT, Apache) need their licence texts in the package, nothing in the desktop itself.
