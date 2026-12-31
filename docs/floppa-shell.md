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

## Order
Never on a PC as the only taskbar before step 6. Each step is measured again; one that brings nothing is not built.
1. The bar in full: all of `floppaos-tasks` (badges, sound, groups, previews, menu, drag, keys), several monitors, scaling, hiding, all settings of the page Taskbar. The cores stay as they are.
2. Tray icons and their menus (core of `floppaos-tray` is there).
3. The panels (network, sound, Bluetooth, power, clock, clipboard, drives, notifications): their cores stay. First step: the QML that exists, in a program that starts when one is opened and ends some time after; so Qt costs nothing while nothing is open. Then drawn by us, the most used first.
4. Wallpaper and desktop icons (core of `floppaos-desktop`).
5. Start menu and its search (KDE's `kicker` and Menu 11 today).
6. Lock screen, shortcuts and D-Bus names that others expect from plasmashell; change-over and way back with `floppaos-desktop-switch`.

Credits: Rust libraries (MIT, Apache) need their licence texts in the package, nothing in the desktop itself.
