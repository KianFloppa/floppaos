# Changelog

FloppaOS has one version number for the Setup Pack (`install.sh`) and the ISO, in the file `VERSION`.
`-dev` means "not released yet". Each package in `packages/` also has its own version (`pkgver`), and every
ISO file carries its build date (`floppaos-YYYY.MM.DD-x86_64.iso`); the list of ISO builds is in
`iso/README.md`.

## Unreleased

- New install image 0.6.44 with the new installer, and FloppaOS Dual Boot 0.1.19, which installs it (before: 0.6.28).
- Installer: a new look. Large steps on the left, own pages for Welcome, Read first, Account, Extra apps and Summary, orange instead of blue on the others. The summary also shows the account and the apps.
- Installer: the page "Extra apps" asks what the PC is for and shows only those three sets. The single apps are behind a button, now with Floppa Cut.
- Installer: Wine is installed at the first start like every other app. Before, a terminal opened at the first login and asked for the password. It can also be added in System Settings, Apps.

## 0.7.15 (2027-01-02)

- System Settings, Icon colors: the background behind the icons can have any color, for example full black. Six to click, a number of one's own, or none.
- All our apps have the same background now. Floppa Studio, FINALS DATA, Cut, Beats, StreamChat, the Launcher and Chat each had a tile of their own in another black or in yellow, and some tiles were smaller than others. Their symbol is taken off it and put on the one of all others. With a color chosen they take it too, in its lighter and darker shades; "Their own colors" keeps the logos as they are. Apps that are installed later get the same look by themselves.
- On a light background the whites of the icons turn dark, and a color that could not be seen on the background becomes lighter or darker. With white or grey the icons have two shades, without the cream color.
- The preview on that page only shows apps that are installed.
- Tray: our apps show the same icon there as in the taskbar, with the color and background that were chosen. Before, each sent a picture of its own that never changed. A red dot over it means something unread (Chat) or live or recording (Floppa Studio), a yellow one paused.
- Clipboard: a paste could give the entry before the chosen one, and then every paste after it as well, until the next start. It happened when a program asked for a copy just as another one was chosen.
- Clipboard: nothing gets lost any more. An app that closed right after copying brought the older copy back, two copies shortly after one another could swallow the first, and an app that empties the clipboard before it fills it got the old thing in between.
- Clipboard: words are in the list at once, also when an app is slow with their formatting (before: up to 8 seconds).

## 0.7.14 (2027-01-01)

- System Settings, new page "Icon colors" (in place of KDE's "Icons"): one color for all our app icons, chosen from nine, as a number, or the same as the system's color, which they then follow. The dark tile behind them can go, and the folders can take the same color. Taskbar and start menu change at once, other open windows when they are opened again. Our own program in Rust (`icon-color`): it writes colored copies into the user's own folder and removes them again with the usual choice. Other icon packs: a button on that page.
- KDE's search is gone from System Settings: "Plasma Search", "File Search" and the settings of KRunner. The start menu has a search of its own, and the index of all files has been off since 0.7.9. "Plasma Style" is gone as well, it had one entry.
- Icons, pointer, window frame, taskbar style and system sounds are called "Floppa" in System Settings. Before, they had the names of the packs they are made from (Fluent dark, WinSur, Willow, Utterly-Round, Ocean). Who made them is in CREDITS.md.
- Game Mode no longer measures FPS in the settings. "More FPS for this PC" (0.7.5) switched two things on and off during a game for ten minutes; in a real match every minute is different, so its answer was chance, and it cost FPS meanwhile. The button is gone, a look that still waits is ended, and what it had switched on is back to normal. Nothing of Game Mode has to be tested or set up. For curious people the measuring stays in the terminal: `sudo floppaos-fps-test`, and new `keep cores`, `keep awake` and `forget`.
- System Settings, Game Mode: "How it works", in three sentences.
- The trial of our own build of AMD's driver (0.7.11) is over for now. It does its work about 11 % faster, but that work is a small part of a picture, and each new Mesa needs a build and a check of its own. The update removes it, the system's driver takes over at once. What we tried and what came out: floppaos.pages.dev/driver/.
- System Settings, About: no list of KDE's authors any more. The license asks for a copyright line, which stays; all names are in the package (`/usr/share/licenses/floppaos-settings/AUTHORS`).

## 0.7.13 (2027-01-01)

- Taskbar: moving apps with the mouse was rewritten. The icon stays at the mouse and goes where it is let go, also when the mouse is fast, leaves the taskbar by a little or another app opens meanwhile. Every monitor's taskbar has an order of its own. Esc or the right button: everything as before. Pulled far away from the taskbar, the app is carried as a file, for the desktop or a folder.
- Taskbar: its small program only tells what has changed instead of the whole list every time.
- Icons: System Settings, its pages, the emoji picker and the Task Manager have the same flat tile, colours and weight as our other apps.
- Floppa Fetch 0.2.0: an own picture (`floppafetch --picture FILE.png`, back with `--picture caracal`), `--width`, `--letters`, `--help`, `--version`. In a narrow terminal only the list is shown and no line breaks. Laptops show their battery.

## 0.7.12 (2027-01-01)

- New, preinstalled: Floppa Fetch (`floppafetch` in the terminal) shows what is in the PC next to the Floppa cat. Our own program in Rust (docs/parts/fetch.md).
- Win+R, Alt+Space, Alt+F2 and the search key open the start menu, whose search finds apps, settings, files, sums and commands, instead of KDE's search bar (KRunner). That one stays installed, because Plasma needs it, but is no longer started. Who had given KDE's bar other keys keeps them. Back: System Settings, Keyboard, Shortcuts.
- About 20 programs for the terminal that nothing in FloppaOS uses are uninstalled, once: among them `man-db`, `usb_modeswitch` with `tcl`, `nvme-cli`, `hdparm`, `gptfdisk`, `dhcpcd`, `wireless_tools`, `terminus-font`. About 39 MB. Whatever was installed by hand, is in use or is needed by another package stays (docs/removed-packages.md).

## 0.7.11 (2027-01-01)

- System Settings, Apps, for AMD cards: "Faster AMD driver (trial)" (`floppaos-radv`). Mesa's RADV in exactly the version of the system, built for processors with AVX2 and with a profile of what games ask for. In our test on a Zen 4 processor it takes drawing orders 11 % faster (that is the driver's part of the work, not FPS). Every build is measured against the normal driver and is only published when it is faster. Steam's containers take it by themselves. When the system gets a newer driver, that one is used until ours is there for it. Uninstalling it brings the normal one back at once. Not tried with a real card yet: docs/graphics-driver.md.

## 0.7.10 (2027-01-01)

- Start menu, Restart: "Restart into Windows" and "Restart to the boot menu" are back. They and the dot for an update that waits for a restart were missing since the new start menu (0.7.3). Both count for one start. New: the PC only restarts after it confirmed the choice (some forget it without an error); otherwise a message says so.
- Start menu: as high as its content. With no pinned apps and no recent files it was a large empty box. It gets tall for the search and the long lists, and stays so until it closes.
- Start menu: the button with the house ("Your files") did nothing since 0.7.3.
- Living desktop: during a game nothing glides, fades or rolls any more, it changes in one step. In our test 2 pictures a minute instead of 308. The place still changes every minute, for OLED screens.

## 0.7.9 (2027-01-01)

- KDE's index of all file names (`baloo`) is off, once for every user from the next login on, and its data is deleted. It started with every login and read the home folder. The start menu and Floppa Files look for files themselves; KDE's own search bar (Alt+Space, Win+R) no longer finds files by name, only apps and recent documents. Back: System Settings, File Search. Who had switched on reading the text inside files keeps it.
- Leftovers of Arch's live stick are uninstalled, once: `zsh` with its settings, `man-pages`, `reflector`, `arch-install-scripts`, `nbd`. Whatever was installed on the PC by hand, is in use or is needed by another package stays. New installs on a real PC no longer get the helpers for virtual PCs (docs/removed-packages.md, `/usr/lib/floppaos/live-leftovers`).
- The command `which` is there again: 0.5.1 had taken it away together with the helpers for virtual PCs.

## 0.7.8 (2027-01-01)

- System Settings, Game Mode, after a game: "Other programs on the graphics card". Twice a minute Game Mode looks at what every other program takes from the card while the game really plays, and shows the average of the biggest. When the card is full, that is what the game misses. Nothing touches the game.
- AMD's own setting for games (the card keeps its clocks up between two frames) is on in every game now. Before it needed the switch of the overclock, although it is none. After the game the card is back to normal. LACT or a card that was set by hand stay as they are.
- Memory is compressed once: Arch's kernel has a compressor of its own switched on (zswap), in front of ours (zram). When the memory got full, the same page was compressed, unpacked and compressed again. It is off where zram is used.

## 0.7.7 (2027-01-01)

- System Settings, Apps: the installed apps come first, "Get apps" is below them. Each app shows its version. "Update" on an app and "Update 3 apps" at the top update only these apps, on the page itself; before, "Update everything" only opened the page Update. An app that depends on system parts says that its update comes with the system update. When new versions need a newer system library than the PC has, the page says so instead of installing something that would not start.
- Konsole and KCalc are uninstalled once, on every PC that has Floppa Terminal and Floppa Calculator. New installs came without them since 30 December, but updates never removed them. Pins on the taskbar and the keys for the terminal go over to ours at the next login. Whoever installs them again keeps them.
- Solaar is uninstalled now. 0.6.68 should have done that, but it shared its "already done" mark with the removal of System Monitor, so it was skipped on most PCs. Who installed it on purpose keeps it.

## 0.7.6 (2027-01-01)

- Only one program looks after the network now. Arch's presets had switched `systemd-networkd` on next to NetworkManager on every installed PC: both asked the router for an address, and the start of the PC waited for both (1.1 to 2 seconds in the test PC). It is switched off with this update, from the next start on. Who has written own rules for it in `/etc/systemd/network` keeps it.
- Also off: services for home folders in a file (`systemd-homed`), containers (`systemd-nsresourced`, 3 to 4 seconds of work at every start in the test PC) and virtual machines of Windows. Each stays where something uses it. Done once: what is switched on again stays on (`/usr/lib/floppaos/quiet-services`).

## 0.7.5 (2027-01-01)

- System Settings, Game Mode: "More FPS for this PC". A button measures in your own game what brings FPS on this PC, and keeps only that. It tries two things, each on and off eight times: other apps only on two cores (processors with six or more), and cores that don't fall into deep sleep. What is better stays on in every game, everything else stays off. About 10 minutes, picture quality stays the same, nothing touches the game. In the terminal it is still `sudo floppaos-fps-test`.

## 0.7.4 (2027-01-01)

- System Settings, Taskbar: after "Put everything back", or after the clock, the wide microphone or the middle was switched, parts of the taskbar sometimes stood in the wrong order, mostly on a busy PC. Plasma gives a part its place only a moment later, and until then the order was mixed. It is kept now, and looked at again a moment later. In our test on GitHub's PC: 3 of 5 runs went wrong before, 0 of 5 now.

## 0.7.3 (2026-12-31)

- Start menu written new (`floppaos-startmenu`), in place of the one made from Menu 11 and KDE's Kicker: a small program in Rust knows the apps, searches, and keeps the pins; what is seen is QML. About 2 MB of memory with 300 apps, and it sleeps until something changes.
- The search finds apps, pages of System Settings, files in your folders, sums ("15% of 80"), commands and web pages, also with one wrong letter. Apps that you start often come first.
- Pins are taken over. Konsole, KCalc and other apps of KDE become ours there when ours are installed. Pins can be dragged; apps can be hidden from "All apps", which is sorted into groups.
- The menu of the taskbar's parts: when the start menu cannot start, KDE's launcher takes its place by itself, like with the other parts (`floppaos-desktop-switch`).

## 0.7.2 (2026-12-31)

- Taskbar menu: "Taskbar settings" opens our page in place of KDE's "Show Panel Configuration". "Add or Manage Widgets" and "Show Alternatives", which could take our parts off the taskbar, are gone from the taskbar's menus (they are switched off by `floppaos-tasks`; without it KDE's come back).
- System Settings, Taskbar: "Put everything back" brings the start button, apps, room, tray and clock back in their order, takes KDE's parts next to ours away, and makes a new taskbar when there is none. The clock can be switched off and on. Parts also get their right place when another one was taken away just before.
- Apps with sound: a round sign like the number of messages, red when it is off, with a speaker of our own that is clear when small.
- Start menu: the icon of our Task Manager.

## 0.7.1 (2026-12-31)

- PC check: written new in Rust, asks everything at the same time (0.09 instead of 0.29 seconds in a test PC), with the same report. With it `floppaos-setup` no longer needs Python. The Python version stays only for the Setup Pack on other systems.
- Two helpers of KDE no longer start with the login, 8 MB less memory: `kaccess` (since Plasma 6.8 only the beep of old X11 programs, sticky keys and the like are KWin's) and `gmenudbusmenuproxy` (for a menu bar at the top of the screen, which FloppaOS does not have). Back: `sudo ln -sf /usr/lib/systemd/user/plasma-kaccess.service /etc/systemd/user/`.

## 0.7.0 (2026-12-31)

- **Floppa Desktop**: seven parts of KDE's desktop are replaced by our own, written new, each with a small program in Rust and what is seen in QML: apps on the taskbar (`floppaos-tasks`), tray (`floppaos-tray`), clipboard, drives, power with brightness, keyboard layout (`floppaos-power`), and the desktop with its icons (`floppaos-desktop`). Settings, pins and places of icons are taken over.
- `floppaos-desktop-switch` changes over at the start of the taskbar, and back when a part is missing, does not load, or the taskbar crashes twice within three minutes. By hand: `/usr/lib/floppaos/desktop-switch back` gives the desktop from before, `on` ours again. KDE's parts stay installed for that.
- Measured in a test PC, all together against KDE's parts: the start of the taskbar needs 16 to 18 % less processor time, 7 to 10 MB less memory, idle the same. Each program sleeps until something happens (0 wake-ups in 20 seconds).
- System Settings, Desktop icons: "My own order" sorted by name, and size, type and date were mixed up, because KDE's settings file describes other numbers than its code uses.
- KDE's window manager stays: our build of it was measured and brought nothing (docs/parts/wm.md).

## 0.6.70 (2026-12-30)

- `sudo floppaos-fps-test`: measures on your own PC, in your own game, whether two ideas bring FPS: other apps only on two cores, and cores that don't sleep deeply. It switches each on and off by turns for about ten minutes, compares FPS and the slowest 1 %, says how sure that is, and puts everything back. Nothing is loaded into the game. Nothing of it is on by default: first it has to show that it helps.

## 0.6.69 (2026-12-30)

- Solaar, which 0.6.68 replaced, is removed with this update, and one that is running is closed, so its icon leaves the tray. Coming from 0.6.67 or older it goes with the update after this one. Who installed it on purpose keeps it.

## 0.6.68 (2026-12-30)

- System Settings, Mouse: DPI and polling rate of Logitech mice come from a small Rust program of our own (floppaos-mouse 8) in place of Solaar, a Python program that stayed in memory with 76 MB for this; ours stays with about 1 MB, and only when something was chosen. Values chosen before are taken over. Solaar itself goes away with the update after this one, unless you installed it yourself or another program needs it. Tested with a pretend Logitech receiver and mouse, not yet with every real model.

## 0.6.67 (2026-12-30)

- App limits: in about one of ten starts of Floppa Browser its tabs had no group of their own, so a limit for tabs did nothing until the next start. A tab carries the name of the process it was copied from for a moment, and was looked at only during its first 0.2 seconds; also, Chromium moves its helper processes one step after itself, and only the first step was undone. The small watcher also no longer stays behind after the browser was closed.
- Calculator and Terminal: their code, website and next releases are in their own repos now.

## 0.6.66 (2026-12-30)

- Notifications (new package floppaos-notifications) in place of KDE's: a small service in Rust takes the messages of all apps, list and pop-ups are ours. Groups by app, buttons and replies, progress of copying and downloads with pause and cancel, previews of files, Do not disturb (by hand, for a time, in fullscreen, by apps). The settings of every app stay as they are. Messages are no longer lost when the taskbar restarts, and should the service ever fail it is there again at once.

## 0.6.65 (2026-12-30)

- Bluetooth menu in the taskbar (new package floppaos-bluetooth) in place of KDE's, with everything it had: on and off, connect, battery, send and browse files, media buttons, details. New: adding a device right in the menu (with codes and number comparison), search, a phone's internet, music or call mode for headsets. While the menu is closed the taskbar is no longer woken up when devices nearby change (in our test 298 instead of 790 to 870 times in 10 seconds). KDE's part for requests from outside and received files stays. Tested with the real Bluetooth service and pretend devices, not yet with real ones.
- Media player in the taskbar (new package floppaos-player) in place of KDE's: a cover of normal size, seek and volume line, shuffle, repeat, speed, several players. Without a real cover it shows a small icon instead of a giant one, and "Nothing is playing" when nothing plays. The media keys work as before.
- Living desktop: "Music" shows cover, title, artist and a thin line of what plays. Nothing to click, gone when nothing plays, can be switched off.
- Clock and calendar in the taskbar (new package floppaos-clock) in place of KDE's. Everything it could is there: days, months, years, week numbers, holidays and other calendar add-ons, several time zones, copying the time. The calendar opens in 21 to 50 ms, before it was 149 to 205 ms (measured in a virtual PC). Existing clocks are taken over with all their settings and keep their place.
- System Settings, Clock (new) in place of KDE's window "Digital Clock Settings", with a live example.

## 0.6.64 (2026-12-30)

- Floppa Terminal (new package floppaos-terminal): tabs, screens side by side, search, links, Ctrl+C and Ctrl+V like on Windows. On new installs it takes the place of Konsole, also for Ctrl + Alt + T. Where Konsole is already installed it stays until you remove it.
- Floppa Calculator (new package floppaos-calculator): exact results, standard, scientific and programmer mode, history. On new installs in place of KCalc.
- Floppa Files 0.1.11: "Open terminal here" opens Floppa Terminal.
- Taskbar: when a hidden sign is open, the grey box stands behind the small arrow and not around the whole tray.
- FloppaOS's name and logo instead of KDE's on the taskbar's own windows and on messages of the system.

## 0.6.63 (2026-12-30)

- Game Mode: during a game the services of the system get a tenth of the processor share, afterwards the usual one. In our test with a pretend game next to a very busy service: 130 to 187 FPS, 1 % low 68 to 96. When no service is busy it changes nothing.
- FloppaOS's own background programs need less than half of the processor time during a game (together about 1 % of one core before). Too little to see in the FPS. Numbers and what was tried without a gain: docs/game-mode-speed.md.

## 0.6.62 (2026-12-30)

- Microphone in the taskbar: while a program uses the microphone the sign shows how loud you are. Small fills the microphone, Wide has a bar next to it, Off is the plain sign (System Settings, Taskbar, or a right click on the sign). Red when it is too loud, crossed out when it is muted. The level is only measured while another program records, and no sound is kept.
- Taskbar: the box behind an open sign, or one with the mouse over it, is grey instead of the accent color.

## 0.6.61 (2026-12-30)

- Network menu in the taskbar (new package floppaos-network) in place of KDE's: a small Rust program talks to NetworkManager and the panel only shows what it says. Wi-Fi, cable, VPN, hotspot, airplane mode, search, speed graph, details, sharing by QR code, password typed right in the list. Networks stay in place while the mouse is over them. While the panel is closed the program only waits. KDE's part that asks for the passwords of VPNs and company networks stays.

## 0.6.60 (2026-12-30)

- Floppa Beats (new optional package floppaos-beats): our own music maker with step patterns, piano roll, playlist, mixer and export. It is not installed by itself: System Settings, Apps, or the installer's page "Extra apps". Both have a new set "Making music". Website: https://floppabeats.pages.dev

## 0.6.59 (2026-12-30)

- System Settings, Fans (new, `fans.rs`): a curve of five points or a ready one (quiet, balanced, cool, full) for each fan of the mainboard (Nuvoton and ITE chips) and of an AMD graphics card, by the temperature of the processor, the graphics card or the hotter of both. "Find" makes one fan loud for a moment. From 92 degrees on every fan runs at full speed, and when the service ends the BIOS gets its fans back. Nothing is changed until a curve is chosen. Game Mode leaves fans with an own curve alone. Tested with pretend fans only, not yet on a real mainboard or card.
- System Settings, Lights (new, `lights.rs`): color, breathing, rainbow or off for all RGB lights or for each device. It uses OpenRGB, which is installed from the page and runs only for the moment of the change. Tested with a pretend OpenRGB only.
- System Settings, Desktop icons (new, `desktop-icons.rs`): seven sizes, space, lines of the name, sorting, rows or columns, side, locked, previews.
- System Settings, Taskbar: size, side, hiding, see-through, floating, window names, grouping, space, previews, windows of this screen or desktop only, sound sign, minimize on click, wheel, middle click; clock with seconds, date and 24 hours. Every setting is tried in the real taskbar and after a new start by `panel-test.yml`.

## 0.6.58 (2026-12-29)

- Floppa Browser 1.0.8: Settings, About, "Check for updates" looks first and says what it found. Only when there is a new version it offers to open Update FloppaOS.

## 0.6.57 (2026-12-29)

- "More space" (the root helper, the page's helper and the Windows clean-up) and Fortnite mode are Rust instead of Python, with the same steps, checks and texts. A change that was begun with the old version goes on with the new one.
- More space: a Windows drive with a space in its name is closed correctly before the change. Before, it could be reported as in use.

## 0.6.56 (2026-12-29)

- Floppa Browser 1.0.7: "Emoji" in the right-click menu of text fields opens the new emoji picker, which puts the emoji into the field. Chromium has this entry only on Windows and macOS; here the browser's own add-on brings it and asks the system (app-limits) to open the picker.

## 0.6.55 (2026-12-29)

- Emoji picker (new package floppaos-emoji, Rust): Win + . opens our own window in place of KDE's. Search in English and German, skin tones, groups, the ones used last. A click or Enter puts the emoji into the program below; KDE's only copies it. In our test it starts in about 0.03 seconds and takes about 10 MB of memory; KDE's took 0.55 seconds and 229 MB. KDE's stays on the disk because it belongs to a larger package, but it is out of the menu.
- Floppa Notepad 1.1.3, Floppa Files 0.1.10, Floppa Task Manager 0.1.4 and Floppa Shot 1.2.5 draw their windows with the processor, and only the parts that changed. The graphics driver is no longer loaded for them. In our test: Notepad 119 to 21 MB, Files 130 to 31 MB, Task Manager 121 to 22 MB, Shot 137 to 44 MB (while taking a picture 230 to 118 MB). They look the same.
- Floppa Notepad: "Emoji" in the right-click menu.
- Floppa Notepad, Files, Media and Shot ask once whether they may update themselves; on FloppaOS the system does that, so nothing asks there.

## 0.6.54 (2026-12-29)

- Living desktop, graphics card list: each app's percent counts 3D and compute only, like the percent of the whole card. Before, an app that read or wrote a video could show more than 100 % (AMD and Intel). On NVIDIA cards an app that draws only now and then no longer shows too much.
- App limits: the open System Settings were listed as "Report a problem", because that entry of the start menu opens them too. They are not listed now, and a program always gets the name of its own entry, also after an update.

## 0.6.53 (2026-12-29)

- Game Mode: when less than 300 MB of the graphics card's memory have been free for 20 seconds and another app holds at least 600 MB of it, a message names that app. Once for each game. AMD cards only so far: NVIDIA's driver does not write this down where Game Mode looks.
- Floppa Shot 1.2.3: with less than 700 MB of graphics memory free, its windows are drawn by the processor.

## 0.6.52 (2026-12-29)

- Living desktop: on each visible screen one small program every 2.5 seconds tells it everything during a game. Before, it started three different ones, about seven starts in six seconds. The frame rate is renewed every 2.5 instead of 2 seconds.
- The check for an NVIDIA card is written in Rust. It runs twice at every start, and the shell script before it started a program for each device in the PC. PCs without an NVIDIA card no longer run the driver step at all.
- System Settings: whether its libraries fit is looked at only after packages have changed, not at every opening.

## 0.6.51 (2026-12-29)

- The program behind the page Graphics card (newest FSR and DLSS, Anti-Lag 2) is written in Rust. On 250 made-up PCs old and new showed and wrote the same. Getting the page's data took 81 ms before and 7 ms now on the build machine.

## 0.6.50 (2026-12-29)

- System Settings called itself "KDE System Settings", with KDE's icon, when it was started in a way that left out KDE's mark in the environment. It has its own name always now. The people who wrote the program it was made from are still named in its About window, in one line.
- The start menu widget's details link to FloppaOS instead of another project's page.
- The program at every login is written in Rust. What happens only once per user is a script of its own that starts only while something of it is left. The daily look at the drives is a systemd timer. On 150 made-up PCs old and new changed the same settings.

## 0.6.49 (2026-12-29)

- The problem report and the program for "Pin to taskbar" are written in Rust (before: Python). Old and new report hid names, addresses and passwords in exactly the same way in 20,000 made-up texts; the taskbar's file came out the same byte for byte.

## 0.6.48 (2026-12-29)

- App limits finds apps by their running programs instead of three fixed group names, so it shows every open app from the start menu. Claude showed as "Not open" and Floppa Browser with far too little memory when they were in a group with another name.
- Every app can get a limit for memory and processor. It counts at once and at every later start (systemd reads it, nothing runs for it in the background).
- The memory of an app includes what is packed smaller. The page is one list, the limits open with "Change".

## 0.6.47 (2026-12-29)

- Update FloppaOS is written in Rust (before: Python). While it looks for updates it says what it does, how much of the package lists has come and how long it has been waiting for a server. The same while an update loads the lists: until now it said nothing there.
- The size of a finished download counts too. Before, finished files could drop out of the count, because pacman gives them the date of the server.
- "Last update" and "Last check" are right again after every look, without opening the page anew.
- The page: version, last check and last update are in the first box, a new box lists what gets updated with old and new version, and no box is stretched over an empty page.
- The programs behind the pages Apps and FloppaOS in numbers, and the one that opens email links, are written in Rust (before: Python). Measured on the build machine: Numbers 42 to 7 ms, Apps 64 to 9 ms. Old and new gave the same answers on 40 made-up systems, 25 sets of apps and 900 email links.

## 0.6.46 (2026-12-29)

- Game Mode: up to now all of the graphics card's memory was protected for the game. An eighth (512 MB to 1.5 GB) is not any more, so the desktop gets memory for its own picture when the card is full. The game can still use it. Reason: on a real PC KWin got no memory for a picture while a screenshot was taken during THE FINALS, and the screens were gone seconds later. That the full card was the cause is likely, not proven.

## 0.6.45 (2026-12-29)

- Floppa Browser 1.0.6: "Memory limits" on the new tab page. On FloppaOS the page asks `app-limits` (native messaging, `app.floppa.limits`), so there is one limiter and one setting, the one in System Settings, App limits. On other systems the browser does it itself and puts unused tabs to sleep.
- Floppa Browser 1.0.6: a sleeping tab gives its memory back. Chromium 159 kept all of it.
- Living desktop: under VRAM, "Desktop" also counted the windows of every open app, because the desktop shows their pictures. They count only for their app now.
- After an update of the taskbar, Update FloppaOS says that a restart is needed.

## 0.6.44 (2026-12-29)

- Games are no longer closed when the memory is full. Until now, Linux ended the biggest program then, and that is the game. Now tabs of the browser go first, other apps make room before it comes to that, and there is spare room on the drive: a file of 8 GB in /var/lib/floppaos/spare. It is only used when the compressed memory is full. It is not made with more than 40 GB of memory, on a drive with less than 38 GB left, or where there is a swap partition already. To do without it: `sudo touch /etc/floppaos/no-spare-memory`, then `sudo /usr/lib/floppaos/spare-memory stop`.
- Game Mode uses big memory pages only from 24 GB on. They cost memory, which was too much for 16 GB.
- Fixed: since 0.6.43 Game Mode took Discord for an ordinary app and gave it less processor time during a game, because App limits puts it in a group of its own.
- Taskbar: with Center, the start button and the apps are in the exact middle of the screen.
- New installer: a design of its own, sets of apps to pick from (gaming, streaming, making videos) and a clear summary. Secure Boot moved from the installer to System Settings.

## 0.6.43 (2026-12-28)

- A click on the mouse wheel scrolls, like on Windows 11: click and move, or hold and pull. In Floppa Browser, Discord and Claude. Before, it pasted the text that was selected last. The old way is a switch in System Settings, Mouse. Old programs that don't use Wayland yet can still paste.
- Mouse, a new page in System Settings in place of KDE's: DPI and polling rate (Logitech), pointer and wheel speed, acceleration, left-handed, direction. Each change counts at once. The program behind it is written in Rust. KDE's page for side buttons is one click away. FloppaOS no longer builds its own copy of KDE's Mouse page.
- App limits, a new page in System Settings: how much memory and processor time Floppa Browser, Discord and Claude may take. For the browser there is one limit for everything together and one for each tab. Nothing is closed at a limit: the kernel packs what was not used for the longest time into compressed memory. Off until you choose one. The program behind it is written in Rust.
- Alt+Tab is FloppaOS's own now: icon and title above a bigger picture of the window, close button, all windows on the screen at once. The other windows no longer turn see-through while you switch, which made KDE's one feel slow.
- Apps: Floppa Cut, FINALS-DATA, Floppa StreamChat, FloppaChat and the Floppa Launcher show their icon before they are installed.
- Apps: Wine is not offered any more. Nothing in FloppaOS uses it, and games from Windows run with Steam's Proton. Whoever has it keeps it.

## 0.6.42 (2026-12-28)

- Taskbar, a new page in System Settings. Icons on the left or in the middle, similar to Windows 11: the start button and the apps are in the middle of the room next to the clock, so a little left of the exact middle of the screen. One taskbar, or one on every monitor: the others get the start button, the apps and the clock, and show only the windows of their own monitor. A monitor that is new gets its taskbar at the next login.
- Kill in the right-click menu of an app is off until you switch it on (System Settings, Taskbar), so nobody hits it by accident.
- The check of the drives is written in Rust now. Start: 35.5 ms before, 2.6 ms now, 13 times faster. Processor time for each check: 36 ms before, 4 ms now, 89 % less. Memory: 14 MB before, 9 MB at most now. Measured on a PC without a real drive, so this is the program itself; the drive's own answer takes as long as before.
- Also in Rust now: what the Secure Boot page asks for every 4 seconds, and what opens the personal folders on Windows drives. The Python versions took 36 ms and about 14 to 16 MB each time.
- The Secure Boot page stops asking when nobody looks at it. The check for "More space" at the login no longer starts Python when there is nothing to do, which was 36 ms of processor time and 15 MB at every login.
- About this PC: the box for a problem opens with a small button.

## 0.6.41 (2026-12-28)

- Taskbar: "Kill" under "Close" in the menu of an app. It ends an app that hangs at once, without asking; what is not saved is lost. New package `floppaos-taskbar`: KDE's taskbar with this one entry added, only used while it fits the installed Plasma. Log out and in once.
- Secure Boot is a page of System Settings now (before: Fortnite mode, which is on the same page). The page shows what is set up, the code for the blue screen and the next step. The installer's tick for it made a key that Fortnite mode does not want; it goes with the next image.
- Apps: sets that select several apps with one click: Gaming, Streaming, Making videos. In System Settings, Apps. Nothing is selected by itself.
- No ads: Floppa Setup is gone. It only offered the Floppa Launcher, and ran at every login. The launcher is the last entry in System Settings, Apps, and is no longer pinned to the taskbar by the look.
- FloppaChat is optional: it is no longer added to PCs that don't have it, and new images come without it. Whoever has it keeps it.

## 0.6.40 (2026-12-28)

- A sound panel of our own, written new in Rust. It opens with a click on the loudspeaker in the taskbar and replaces KDE's. Every program has its own volume from 0 to 200 % (100 % is normal and stays the default), and each one is remembered. You see what is playing right now, choose the speakers for each program, mute, set left and right, pick the microphone and see which program listens to it.
- The page Sound in System Settings is new too and shows the same, with a test sound for the speakers.
- Over 100 % very loud moments can crackle, because the sound can't get louder than the speakers allow. Then take a little less.
- The volume keys and the picture on the screen when you press them are still KDE's.

## 0.6.39 (2026-12-27)

- Floppa Cut, a new video editor of our own, can be added with one click: System Settings, Apps. It cuts, moves and trims clips, puts title, caption and credit around them (square or vertical, with a blurred background), zooms, and exports with the graphics card. FFmpeg comes with it. It is not installed by itself.

## 0.6.38 (2026-12-27)

- Report a problem: a box in About this PC (also in the start menu and in the menu of System Settings). It adds what is needed to find a problem: graphics cards with their drivers and screens, kernel messages about the graphics card, errors since the start and how the start before ended, services and programs that crashed, versions, drives, Game Mode and the last updates. The whole text is shown first and only a click sends it. User, PC and Wi-Fi names, addresses and serial numbers are taken out on the PC. `floppaos-report` does the same in a terminal, also when the desktop doesn't start.
- The reports from the pages Update, Apps, Graphics card, More space and Numbers hold all of that too.
- Laptops with two graphics cards (the one in the processor and an NVIDIA card): Steam, its games and Epic Games start on the NVIDIA card. Before, some games ran on the slow one. Tested with pretend cards, not on a real laptop yet.

## 0.6.37 (2026-12-27)

- Update FloppaOS: FINALS-DATA, Floppa StreamChat, FloppaChat and Floppa Launcher are no longer offered when the app has already updated itself. An older package also can't put an older version back.
- Update FloppaOS: Floppa Studio has the same version number here and in its own updater. Before, 0.8.7 was offered again as 0.8.7.0.
- The page looks again as soon as you come back to it when it had found updates.
- FINALS-DATA 1.15.0: its keys work everywhere on the desktop, and the app over the game always fits on the screen.

## 0.6.36 (2026-12-27)

- Jobs that start by themselves (SSD tidying, the newest GE-Proton and the like) also wait while Floppa Studio or OBS is open, not only during a game. What you start by hand always runs: checking for updates and installing them works during a stream too.
- FINALS-DATA 1.14.0: lobby ranks need less than half the work, on one or two threads that only get what the game leaves. Before: up to six at full priority. The choice between Light and Live is on top of its settings.
- Floppa StreamChat 0.5.34: no looking for updates and no downloads by itself while you play or stream.

## 0.6.35 (2026-12-27)

- Game Mode, network: a jumpy Wi-Fi no longer slows the whole PC down during a game. The queue took every late ping for a full line and went down to a quarter of the speed. Now it notices when slower doesn't help, goes back at once, and downloads always keep 12 Mbit/s as far as the line has them. Simulated Wi-Fi with 50 Mbit/s whose ping jumps a third of the time: 39 Mbit/s on average, before 12.
- Game Mode, network: on Wi-Fi a line that was measured in a bad moment is found out during a game, and the next game starts with the better number.

## 0.6.34 (2026-12-27)

- Game Mode: Steam's own windows (store, friends, overlay) step back while a game runs. They live in the game's group, so "all other apps step back" never reached them. With pretend apps on 4 cores (`tools/cpulab`): 216 FPS, 133 with busy Steam windows, 199 when they step back.
- Game Mode: jobs the system does once a day or a week (SSD tidying, the manuals' index, Arch's keys, the newest GE-Proton) wait until the game is over (`gamemode wait`).
- FINALS-DATA 1.13.1: doesn't look for updates while THE FINALS runs.
- Floppa Studio 0.8.6: no crash after switching the encoder, the graphics card's encoder tries again with safe settings, and the message says the real reason.

## 0.6.33 (2026-12-27)

- Living desktop: FPS are exactly the game's now. 0.6.31 counted every picture the screen showed, with the pointer and overlays, which is more than the game makes. `fps.rs` listens to the X server instead: a game tells it about every finished picture (Present, CompleteNotify). Tested with pretend games at 60, 143 and 280 next to a faster program (`tools/fpslab`). A game that draws through Wayland itself shows no number.
- Floppa Studio 0.8.5: streams start with a setup from Windows, a clear message when one doesn't, connects to Floppa StreamChat by itself.

## 0.6.32 (2026-12-27)

- System Settings: Living desktop is a page of its own (`packages/floppaos-settings/living`, program `living.rs`), with a switch, instead of a way to KDE's Wallpaper page. It shows the desktop's own settings (config.qml), every change counts at once and on every screen.
- System Settings: Wi-Fi & Internet has an icon of ours.
- Game Mode: "Big downloads wait" is called "Slow down downloads while I play", and more downloaders are known (curl, wget, aria2c, yt-dlp, rclone, Syncthing, Discover).

## 0.6.31 (2026-12-27)

- Living desktop: FPS while a game runs. The kernel reports every picture that went to a screen (`drm_vblank_event_delivered`), a program of thirteen lines in it counts them (`usage.rs`, Frames); the desktop asks every three seconds. The game is not touched, nothing is drawn in it. It counts pictures that were shown, so never more than the screen's Hz. Off: System Settings, Living desktop, FPS.
- FINALS-DATA: the new logo also in the taskbar and the menu. A new logo gets a new file name now, because desktops keep the picture they loaded for a name.
- Floppa Studio 0.8.4: a source that shows only the game, no permission questions, own icon for native sources.

## 0.6.30 (2026-12-27)

- Wi-Fi & Internet: every access point shows which Wi-Fi it can do (4 to 7). The switch for the search is turned around: "Don't interrupt my game with searches", on by default on PCs.
- Wi-Fi & Internet: the name of the network, addresses and the networks around are hidden until "Show names and addresses" is pressed. A test belongs to its access point; with two or more tested, the page compares them and names the best.
- System Settings: buttons are a hair wider than their words. Before, some ended in dots ("Search aga...").

## 0.6.29 (2026-12-27)

- System Settings: our own page Wi-Fi & Internet (`packages/floppaos-settings/internet`, program `internet.rs`). Signal, band, Wi-Fi generation, the name of the chip, its driver and software (and whether that version has a known problem), router or repeater, networks and passwords, and a test of 12 seconds that says whether the Wi-Fi or the line behind the router is the problem. KDE's page is a button there (VPN and special settings), the proxy too.
- Wi-Fi: no search for other networks while connected. NetworkManager lets wpa_supplicant search every 30 seconds when the signal is below -70 dBm, and the chip leaves its channel for that. Off on PCs, on for laptops, with a switch. The list and a lost connection still search.
- Wi-Fi: choose the access point (the router instead of the repeater). A request, not a lock: when it is gone, the PC takes another one.
- Tested with pretend radios, a router and a repeater (`tools/wifilab`).
- Living desktop: the totals "Downloaded" and "Uploaded" are gone.
- FINALS-DATA: new name and logo.
- New install image 0.6.28 and FloppaOS Dual Boot 0.1.18, which installs it (before: 0.6.11).

## 0.6.28 (2026-12-26)

- System Settings: Game Mode, Graphics card, Update, Apps, More space and Numbers could change their size forever at some sizes of the window (new in 0.6.26). The scroll bar made the page narrower, the page started fitting itself again, the bar went away, and so on. Pages now only get smaller until the window itself gets another size, and the bar no longer comes and goes by itself. New test: 144 windows with changing numbers have to become calm (`packages/floppaos-settings/tool/fit.py`, in quick-test).
- Microphone: with more than one connected, the page shows them all. A click makes one the main microphone, and running apps that listen to "Default" go over to it at once.
- Floppa Studio 0.8.2: takes the picture of a screen straight from KDE, without the question which screen may be shared.

## 0.6.27 (2026-12-26)

- More space: a Windows drive with blocks that are marked in use but belong to no file no longer needs Windows and chkdsk (report EM9JLU: 15 of them, 60 KB, still there after a start of Windows). Our `ntfsresize` leaves them alone: they stay marked, nothing is written there, and the drive can't get smaller than up to the last one (`packages/floppa-ntfsresize/orphans.patch`, `tools/space-test/orphans.sh`). Real errors still stop it.
- Microphone: "Maximum" is the end of the slider and +20 dB (ten times the signal; before: +16, and the slider went to 18). The button that fits what is set is always marked. The page says when nothing comes in at all. Discord, Steam and browsers can't turn the microphone down for everybody any more. Measured with recordings in all three kinds of apps (`tools/mic-test.sh`).
- Living desktop, settings: a new page with a big picture that shows every change at once, and tiles instead of a long list.
- Living desktop: a last row that isn't full stands in the middle (Clock and Outline, can be turned off). "Which app" and the power of the graphics card work right after an update: their helper was only started with the next start of the PC, and KDE's own number for the power is missing on some cards.
- Living desktop: during a game numbers change without rolling. That draws about 7 pictures in 10 seconds instead of about 630, so the graphics card has more left for the game. The helper for "which app" needs 40 % less processor time.
- Game Mode, Network: a slower line is followed a bit more gently, so downloads keep more of it.

## 0.6.26 (2026-12-26)

- Game Mode, Network: follows a line that is slower than measured. While something fills it and the ping rises, the queue moves below what really gets through, and carefully up again later. On a simulated line that only gave 60 % (upload and download at once) the ping stayed at 21 ms after a few seconds, instead of about 250 ms.
- Game Mode, Network: the network card doesn't fall asleep between two packets (PCI Express power saving, its own power saving), and on Wi-Fi the game's packets are marked so they go first in the air. Everything goes back after the game. The ping is measured twice a second.
- Living desktop: which app uses the most, under CPU, GPU, RAM, VRAM, internet and disk (one checkmark, another one for the top three). `packages/floppaos-setup/usage.rs`: runs only while the desktop asks, and ends by itself. The internet for each app is counted by a tiny program in the kernel that sees lengths and ports, never what is in the packets.
- Living desktop, new numbers: disk, clock of CPU and GPU, power of the graphics card, internet since the PC started. Many numbers stand in columns, with room between them.
- Overclock: five levels with names instead of seven steps, the default in the middle: Ultra efficient (75 % power), Efficient (90 %), Recommended, Overclocked, Maximum. The numbers are new, from what cards of each series run stable with. On RX 9000 the old steps took voltage away and raised the clock at the same time (level 7: -70 mV, +280 MHz), which crashed cool cards; now Recommended is -30 mV with the clock as it comes, Maximum -50 mV and +100 MHz. NVIDIA: +50, +100, +150 MHz (RTX 50: +100, +150, +200). Everybody starts at Recommended again.
- System Settings: our pages fit the window exactly. They were always a little higher than it, so there was a bit to scroll; when one is up to a quarter too high it gets a little smaller now.
- Building and testing takes less time: tests run side by side, the pages of the settings are tried all at once, downloads are kept, and the files that were tested on a branch go online themselves instead of being built again.

## 0.6.25 (2026-12-26)

- Game Mode: all other open apps step back during a game. They only get the processor time that the game leaves (`cpu.idle`), so they go on working, but the game never waits for them. Voice chat, the stream, Floppa StreamChat, FINALS DATA and music are excepted. `tools/cpulab` measures what that is worth on every change.
- Game Mode: Linux doesn't tidy up its memory in the middle of a game, and with 16 GB or more games get big memory pages. Everything goes back after the game.
- Finished shaders of games get up to 12 GB (before: 1 GB), so games don't stutter again because the oldest were thrown away. Counts from the next sign-in on.
- Overclock: level 7 is the end (-70 mV, +280 MHz on RX 9000), for every card. Everything above crashed on the first card it was tried on, with good temperatures. Who had more is on 7 now. The bar shows in red from which level on the card has crashed.
- Overclock knows the card: RX 9000 get less voltage and more clock, RX 7000 only less voltage, older ones only more power. The page shows only what the card can do.
- Overclock for NVIDIA cards: the highest power limit and a higher clock (20 MHz per level, RTX 50: 40), faster video memory as a switch, under 90 °C, everything back after the game. Through NVIDIA's own driver library (NVML), without a restart. Tested with a pretend card only, not on a real one yet.
- Right-click on the taskbar: "Restart taskbar" (`packages/floppaos-setup/taskbar.rs`). Also with Win+Ctrl+Shift+B, because a frozen taskbar opens no menu, and by itself after Linux had to reset the graphics card. Windows and games stay open. One that hangs is ended after 3 seconds.
- Floppa Studio 0.8.1: finds your setup on the Windows drive by itself and copies it over, and banners in new shapes.

## 0.6.24 (2026-12-26)

- Living desktop during a game: OVERCLOCK LEVEL next to GAME MODE ON, how long you play, and signs with a green, yellow or red light: NETWORK OPTIMIZED with the chosen mode (NETWORK READY while nobody plays), CONNECTION STABLE / UNSTABLE / PACKET LOSS / CONNECTION LOST, LIVE with the stream's Mbit/s, DOWNLOADS WAIT. A sign that can't be known is left out. Ping and packet loss are two new numbers (a switch in Wallpaper). The look "Wander" can no longer leave the screen.
- Update FloppaOS: "The update did not finish. It was interrupted." came about 6 seconds after every click, although the update went on and finished. Newer versions of `systemd-run` change `$$` in a command to `$`, so the page never learned the number of its own work. The button "Send this error" no longer lies on top of the headline.
- Game Mode, Network: the name of the last game counted as a running game, so the order of the network was on all the time (0.6.23) and the line test refused to start. The top of the page now says what is chosen and if it is on.
- Game Mode's network service judges the connection from the last 30 seconds, asks Linux for its counters once instead of three times, and reads who a program is only once instead of every 2 seconds.

## 0.6.23 (2026-12-26)

- Game Mode has a part "Network": while a Steam game runs, the apps on this PC take turns on the internet line. The game goes first, then voice chat and the stream, then the rest (`packages/floppaos-setup/gamenet.rs`, a service of its own). Four modes: Game and stream (default), Game only, Custom with your own order, Off. On a simulated line (40 up, 100 down) with a stream, an upload and a Steam download at once, the ping stays at 21 ms instead of 245 ms; measured on every change by `tools/netlab`.
- Big downloads (Steam, Epic, system updates) wait while you play, with a switch. Cable or Wi-Fi is found by itself: Wi-Fi's power saving goes off, network cards report packets at once. The line is measured once by itself, or with a button. Everything goes back after the game.
- Update FloppaOS: an update whose watcher ended was called "interrupted" although it went on and finished. The page follows it to its end now, and after a problem it looks again before it says that something went wrong.
- Update FloppaOS looks for updates again when you come back to the page and every 5 minutes while it is open: "Everything is up to date" could be hours old.
- Fixed: text on top of other text on the pages Update, Apps, Graphics card, More space and Numbers when a report or a problem made the page longer than the window.

## 0.6.22 (2026-12-26)

- Fortnite mode for NVIDIA cards (GTX 16, RTX 20 and newer): it starts Ubuntu's kernel with NVIDIA's own driver, both signed by Canonical, because Epic's anti-cheat wants the driver signed by a known distribution too (new optional package `floppaos-fortnite-nvidia`, about 500 MB). The driver's other parts in the fitting version are laid over the installed ones only while Fortnite mode runs. Tested in a virtual PC with Secure Boot; not yet with a real NVIDIA card or Fortnite itself.
- Fortnite mode says when it can't work: cards NVIDIA's driver no longer supports, PCs that only know Microsoft's key from 2023, and PCs that also have Ubuntu on the same start partition.

## 0.6.21 (2026-12-26)

- NVIDIA RTX cards: "Newest DLSS in all Windows games" on the page Graphics card. It installs GE-Proton and lets NVIDIA's own updater bring the newest DLSS (`PROTON_ENABLE_NGX_UPDATER`); the games' folders stay as they are. The page also shows what THE FINALS uses (DLSS, Reflex) and can show the DLSS version once. Not tested on a real card yet.
- More space: when the Windows drive has errors, the page says exactly how to repair them (`chkdsk C: /f`) instead of only "start Windows".
- "Send this error to FloppaOS" on the pages Update, Apps, Graphics card, More space and Numbers: shows the exact text first and sends it only then. No names, deleted after 30 days.

## 0.6.20 (2026-12-26)

- Fixed: the overclock bar, its buttons, the live numbers and the fan choices on the Game Mode page stayed hidden (0.6.14 to 0.6.19). The tests now load the pages the way a real PC does.
- A large sign on the pages Game Mode and Graphics card: AMD MODE, NVIDIA MODE or INTEL MODE, with the card's name and what is on for it.
- Graphics card: load, heat and power of the last two minutes as a graph, a button to the overclock, and one to FINALS DATA when it has locked the game's settings. Counter-Strike 2, Dota 2 and Team Fortress 2 are not offered their Windows version any more.
- System Settings leaves out Device Actions, Device Auto-Mount, cameras, background services and web search keywords. `kcmshell6 kcm_solid_actions` and so on still open them.
- Firefox from early versions goes when nobody on the PC ever started it.

## 0.6.19 (2026-12-26)

- Dolphin is no longer installed and goes with this update, with the parts only it needed. Floppa Files has its network drives and phones since 0.6.3. The start menu's "Show more" under the recent files opens Floppa Files.

## 0.6.18 (2026-12-26)

- Game Mode controls the processor and case fans on mainboards with a Nuvoton or ITE chip that Linux can set (drivers nct6775 and it87): from 86 °C on they go to the top at once and stay there until the processor was under 78 °C for half a minute. Choices on the page: when it gets hot, always full in games, or left to the BIOS. Fans are never turned below what the BIOS wants, and get back to it after the game. Tested with a pretend mainboard only.

## 0.6.17 (2026-12-26)

- **More space** is a page inside the settings window, the last of FloppaOS's own windows that was missing there. The program that changes the drives (`space`) is the same as before. PyQt, which only these windows needed, is no longer installed and goes when nothing else uses it.
- Open Windows drive also works when Windows did not close the drive properly: it tries ntfs-3g after the kernel's own driver, and only opens the drive for looking when Windows is asleep on it.
- The window About System Settings: FloppaOS's version, our page for problems instead of KDE's, and the people behind KDE's System Settings as credits.
- Right-click on the empty part of the taskbar: Task Manager has its own icon, and the entry "Configure FloppaOS taskbar space", which opened an empty window, is gone.
- **Living desktop:** shows "GAME MODE ON" and the game while Game Mode works (can be switched off), and arrows next to Down and Up that move when something comes through. New look "Console", new color green, new switch "Each number in its own color". The date is English like the rest.
- Updates and other work started in the settings run in a place of their own, so nothing that ends the settings can end them.

## 0.6.16 (2026-12-26)

- **Update** lists the open apps that still run in their old version, with a button to restart each or all of them. System Settings starts itself again after an update that changed it.
- **About this PC** shows the health, temperature and age of the built-in drives, as they report it themselves. Info Center (kinfocenter) and plasma-disks are no longer installed and go with this update; the warning about a failing drive is our own now (`drive-health`, two minutes after login and once a day).

## 0.6.15 (2026-12-26)

- **Update FloppaOS, Apps, Graphics card and FloppaOS in numbers** are pages inside the settings window and use its whole width. Their four windows (Python and Qt) are gone; what is left are small programs without a window that only run when a page asks. All four pages share one engine (`packages/floppaos-settings/tool`).
- Update shows when it last looked for updates and when the last update was installed.
- An update, a download or an installation goes on when the settings are closed, and the page shows it again when it is opened.

## 0.6.14 (2026-12-26)

- Game Mode's page shows every click at once. Until now it waited for the service, which looks every 4 seconds, and jumped back meanwhile. Fast clicks are collected, only the last one counts.
- "Full speed" was a misleading name, because higher steps are faster. The page now says "Level 5 of 12", and that level is called Recommended. The steps in the bar can be clicked. Text and boxes grow with the window, so a large screen is used to the bottom.
- Switching the overclock off and on is instant: only the very first time builds the start image. The chosen level stays.

## 0.6.13 (2026-12-26)

- **Game Mode** opens inside the settings window and uses its whole width, like Power and Fortnite mode: tuning with a bar for the steps and the card's live numbers, the last game, what is on while you play, and what could be faster. The small Rust tool looks at the PC instead of a Python program.


## 0.6.12 (2026-12-26)

- Game Mode never lowers the graphics card tuning by itself any more. Until now a hang, a PC that went off or a crash report that named the card took two steps away for good (20 mV and 80 MHz) and only the small print showed it. Everyone starts at Full speed again (50 mV less, 200 MHz more, highest power limit). A crash is written down and shown, with the level it happened at.
- New buttons: one step more or less (10 mV and 40 MHz each), up to 120 mV less and 480 MHz more, and back to Full speed. New switch for about 4 % faster video memory, off unless somebody tries it.
- While a game runs, it gets three times the processor time of any other single program when all cores are busy. The desktop and sound keep theirs.
- Game Mode's window opens as high as its three parts need, not twice as high.
- Floppa Files 0.1.8 opens packed files from the browser and other programs, and unpacks 7z and rar files with a password. Ark is no longer installed and goes with this update.
- New install image 0.6.11 and Dual Boot 0.1.17, which installs it.

## 0.6.11 (2026-12-26)

- System Settings starts with our own page: everything people need most as large tiles over the whole window, animation speed, and one or two clicks for files. It replaces KDE's Quick Settings with its choice of Breeze.
- Our own pages **About this PC** and **Fortnite mode** open inside the settings window and use its whole width. Fortnite mode was a program of its own.
- New page **Microphone**: louder than 100 % (Normal, Louder, Double, Maximum, or exactly in decibels) with a live level bar that says when it is too loud. Counts for every app.
- **Power**: with Windows on the PC, what starts by itself when it is switched on (FloppaOS, Windows or nothing) and how long the menu waits. Asked once at login. FloppaOS's menu goes back to the front of the PC's own start list if Windows pushed itself there.
- The settings window has our icon in its title bar too. Breeze is gone from the splash screens and the global themes.
- Apps does not offer LACT and MangoHud any more: Game Mode does what LACT does, and Steam shows the FPS itself. PCs that have them keep them.
- "Email" is called "Email in the browser": it opens the mail site in the browser.

## 0.6.10 (2026-12-26)

- "Update FloppaOS" loads the desktop and the start menu again by itself when they changed. Before, their changes only showed after signing in again.
- Installer: the page "Floppa games" is gone. "Extra apps" offers a few optional apps, none ticked. The Floppa Launcher is not installed by default any more (System Settings, Apps has it), and nobody is asked about it at the first login. PCs that have it keep it.
- Dual Boot 0.1.16 (Windows app): when Windows gives up while making its drive smaller ("There are not enough resources to complete the operation", report YPCBZW), it goes on in smaller steps, moves the file list, puts the free space together, and gives the drive its old size back if nothing helps. It also stays away from the last tenth of what Windows promises, and the report lists what was tried.

## 0.6.9 (2026-12-26)

- Power is a page inside the System Settings window now (`packages/floppaos-settings/power`, C++ and QML), not a program of its own. It opens in about 25 ms instead of 110 and needs 5 MB instead of 61 (measured in the cloud).

## 0.6.8 (2026-12-26)

- Floppa Files 0.1.7: search by kind, size and date and inside text and Office files; preview of the selected file with Alt+P.
- FINALS DATA 1.9.0: its own text reader for lobby ranks, so `tesseract` is not a dependency any more.

## 0.6.7 (2026-12-26)

- System Settings is our own program now (new package `floppaos-settings`): built from KDE's source with our name, icon and start page, without the Help button and without links to other projects' websites. KDE's own stays installed and starts by itself when ours can't.
- New page **Power** in place of KDE's Power Management: three quick choices (Always ready, Normal, Save power), then screen, sleep, power button and speed. On laptops separately for plugged in, battery and almost empty.
- Living desktop: short names (CPU, GPU, RAM, VRAM, CPU temp, GPU temp), and the internet speed shows Down and Up. The speed is measured from the counted bytes and the real time; KDE's sensor assumes exactly one second between two readings and jumped around.

## 0.6.6 (2026-12-26)

- More space for FloppaOS: a new button **Clean up Windows**. It lists leftovers on the Windows drive with their size (temporary files, downloaded updates, crash files, graphics and browser caches, old Windows versions, recycle bin) and Steam's games there, each with a tick. Links are never followed, only fixed places are looked at, and nothing happens while Windows is only asleep.

## 0.6.5 (2026-12-26)

- Game Mode: when a game with Unreal Engine (like THE FINALS) crashes, its crash report is read. If it names the graphics card, the tuning goes back two steps by itself, as after a hang. The page shows the last crash and whether the card or the game was the reason.

## 0.6.4 (2026-12-26)

- Floppa Files 0.1.6: Windows drives open even when Windows did not close them ("fast startup"). If Windows is asleep on the drive, it opens for looking only and the app says how to change that. The password is asked once.

## 0.6.3 (2026-12-26)

- Floppa Files 0.1.5: network drives (Windows shares, SSH, FTP, WebDAV) and phones by cable, in the list on the left.
- AMD graphics: when the FSR text in a game comes from the launch options in Steam, the page says so and removes it there. Before, the text could not be switched off in that case.

## 0.6.2 (2026-12-26)

- **Fortnite mode** (System Settings). Epic's anti-cheat (EAC v2) only accepts a kernel signed by a known distribution. With Secure Boot on, FloppaOS now starts with Fedora's signed kernel, lockdown, no kexec and a translating IOMMU; with Secure Boot off everything is as before. No key is added to the PC. The page shows in green and red what is missing and has one button for the next step. Tested in a virtual PC with Secure Boot and a TPM; whether Fortnite itself accepts it is not known yet. AMD and Intel graphics only.
- Floppa Files 0.1.4: files into a zip and out of it, redo (Ctrl+Y), closed tabs come back (Ctrl+Shift+T), folder suggestions while typing an address, links, "Always open this kind with", checksums.
- Floppa Files 0.1.3: a button to check for updates, and the taskbar shows the new logo.
- Floppa Files 0.1.2: new logo, two folders side by side (F3), and zip files open like folders.
- Floppa Files 0.1.1: F2 renames many files at once, and thousands of small files copy in half the time.

## 0.6.1 (2026-12-25)

- AMD graphics: a switch for Anti-Lag 2 in THE FINALS. It changes one line in the file the game's own menu writes; during a match it waits until the game is closed. A file locked by FINALS DATA is left alone.
- AMD graphics: the FSR version on screen is shown for one start of a game and then gone by itself. Before, it stayed until it was switched off and the game was started again. Whoever has it on now gets rid of it with this update, at the next start of the game.
- AMD graphics: side by side, green, yellow or red, one verdict at the top, and which upscaling THE FINALS uses.

## 0.6.0 (2026-12-25)

- **NVIDIA graphics cards (GTX 16, RTX 20 and newer).** The installer puts NVIDIA's own driver on the PC, without internet, so it works from the first start. PCs with an AMD card get none of it. Checked with a pretend card and the real driver; reports from real cards are welcome.
- "AMD graphics" is now "Graphics card": it also shows an NVIDIA card, its driver, and what to do when the driver is missing.
- Game Mode also shows load, heat, clock and power of an NVIDIA card, whether Resizable BAR is on, and whether the card sits in a slow slot.
- The PC check knows NVIDIA cards.
- FloppaOS updates no longer build the boot image each time (since 0.5.9): faster updates.

## 0.5.10 (2026-12-25)

- **Floppa Files** (`floppaos-files` 0.1.0), our own file manager in Rust, also for Windows: https://floppafilemanager.pages.dev. It opens folders, answers "Show in folder" of browsers and Steam, takes Dolphin's place in the taskbar and on Win+E. Dolphin stays installed for network addresses and phones.

## 0.5.9 (2026-12-25)

- **NVIDIA, first step (early test, no real card seen yet).** An NVIDIA card no longer risks a black screen: the open driver that needs missing firmware stays out, on the USB stick and on the installed system. At the first start with internet FloppaOS installs NVIDIA's own driver for GTX 16, RTX 20 and newer cards and asks for one restart. Older cards keep a simple picture without fast graphics.

## 0.5.8 (2026-12-25)

- Game Mode page: every line is green (good), yellow (could be better) or red (a problem), and the top says it in one sentence. "Ready" and "Not needed" are green.
- "Last game": what limited the FPS, average clock and power, graphics card and processor heat, each with a verdict. Kept in `/var/lib/floppaos-gamemode/last-game`; before, every update or restart forgot it.

## 0.5.7 (2026-12-25)

- Full speed: the fan follows the heat directly (35 % from 60 °C, 90 % at 84 °C or a hottest spot of 94 °C) instead of 5 to 10 % more every 4 seconds. On a real RX 9060 XT at 184 W and 3367 MHz the hottest spot had reached 107 °C with the fan at 1163 rpm. The page shows the fan's lowest speed.

## 0.5.6 (2026-12-25)

- Game Mode: an update while a game runs replaces the service at once. Before, the old version went on until the next start of the PC, so the fix of 0.5.5 did not reach people who were playing.

## 0.5.5 (2026-12-25)

- **Fixed: Full speed slowed cards down** (0.5.2 to 0.5.4). It kept the chip's hottest spot under 90 °C, but that spot is always 15 to 30 °C warmer than the temperature people know and made for about 110 °C. A real RX 9060 XT was held at 117 W instead of 160 W. Now the edge stays under 90 °C and the hottest spot under 100 °C, the limit never goes below the card's normal one (a test tries every combination), and the fan's lowest speed goes up first (`fan_minimum_pwm`, up to 85 %).
- Game Mode page: three parts side by side, larger text, no scrolling; shows both temperatures and the fan.
- Video memory for the game: also works when Steam was started by another program, and the journal says what is missing.
- AMD graphics: the switch for the FSR text wins over launch options and old session variables. The Anti-Lag 2 line shows what THE FINALS has set.

## 0.5.4 (2026-12-25)

- Full speed also raises the clock limit by 200 MHz (cards with a clock offset, such as the RX 9000 series). After a hang voltage and clock go back together: 20 mV and 80 MHz. The page shows the value the card reports back. The video memory is left alone: reports about it on these cards range from "runs" to "crashes at once", and too much of it costs FPS without any crash.

## 0.5.3 (2026-12-25)

- Graphics card tuning shows what it really does, read back from the card and not from what was asked for: power limit before and after, voltage, game clocks, and live clock, watts, heat and load.
- Graphics card tuning: "Find this card's limit" is gone. What a card can take differs from game to game, so a limit found in one says little about the next. Full speed is a simple switch now; who had the search on gets Full speed.
- Switching it on without an AMD card no longer leaves a setting behind.
- For developers: `tools/quick-test.sh` checks the system parts in a small booted system in about 1.5 minutes. The icon package is only rebuilt when icons change.

## 0.5.2 (2026-12-25)

- **Graphics card tuning** for AMD cards on the Game Mode page, off by default. "Full speed" works from the first game on without any test: the highest power limit the card allows and 50 mV less voltage. Its hottest spot stays under 90 °C: every 4 seconds the service looks at the heat and at how fast it rises, and takes power back in time. "Find this card's limit" is optional and takes off 10 mV more after every 10 minutes of play, at most 100 mV. After a hang of the card or the PC both go back two steps and stay there. Only set while a game runs, gone after every restart. Works at once: the driver's game profile (3D_FULL_SCREEN, the card keeps its clocks up between frames) needs no restart. More power and less voltage join in after the next one, because they need the driver's overdrive bit (`/etc/modprobe.d/floppaos-amdgpu.conf`, written when switched on). It does nothing while LACT runs. Not tested on a real card yet, only on a pretend one (`test-gamemode.sh`).
- **Speed check** on the Game Mode page: Resizable BAR, the lanes of the graphics card's slot, the RAM's speed and number of modules, each monitor's refresh rate, and ntsync. It only reads, and says where to change what is off. The RAM's data comes from the mainboard's list (SMBIOS), which only the Game Mode service may read.
- Speed check, first line: what limited the FPS in the last game. While a game runs, the service reads how busy the graphics card is and both temperatures every 4 seconds (only from Linux's own sensors, never from the game).
- **ntsync** is loaded at the start (`ntsync-autoload`). Arch only installs that with Wine, so FloppaOS did not have it; GE-Proton uses it by itself when it is there.

## 0.5.1 (2026-12-25)

- **More space for FloppaOS**: the last check before the switch stopped with "The copy is not the same as the original" when a service's temporary folder had just disappeared (from the start; it depended on the timing). It now leaves such folders out, and brings over what changed meanwhile up to two times before it gives up. New: **Try again** after a move that did not work. It keeps the copy, so only the part at the restart runs again.
- **FloppaOS in numbers** (`floppaos-numbers`; System Settings and start menu): the disk split into system (needed), optional (apps FloppaOS comes with), yours, kept update downloads and free space, and what a new installation needs. The split follows pacman's own database: what was there on the first day, what the packages need, and which have a start menu entry.
- System Settings lists only FloppaOS's own icons, cursors, colors, Plasma style, look and system sounds. Breeze, Fluent, Adwaita and the others are hidden or removed (`packages/floppaos-look/left-out`), except where a user has one of them chosen. Themes people install themselves stay. Breeze stays as the hidden base, because Plasma needs it.
- System Settings hides the pages for touchscreen, touchpad, drawing tablet and on-screen keyboard while the PC has no such hardware (checked at every login), and Activities and KWin Scripts once.
- System Settings opens 25 % bigger on screens with at least 1100 usable lines (`/usr/local/bin/systemsettings`). Off: write `1` into `~/.config/floppaos/settings-scale`.
- Email (`floppaos-mail`): email links open the mail site in the browser; asks once for Proton Mail, Gmail or Outlook. Now there is something of our own to choose under Default Applications.
- open-vm-tools, virtualbox-guest-utils, hyperv and qemu-guest-agent are removed once from real PCs. Inside a virtual PC they stay.
- Floppa Task Manager 0.1.3: shows when Game Mode is on; the small start partition is no longer listed as a disk.

## 0.5.0 (2026-12-25)

- **Game Mode** (`packages/floppaos-setup/gamemode.rs`, Rust, standard library only; System Settings, Game Mode): a small system service that notices Steam games by Steam's own helper process. While one runs: power profile "performance" held at power-profiles-daemon, `kernel.split_lock_mitigate=0` (only on processors that detect split locks), the game's video memory protected through the kernel's dmem cgroup controller, and the cache half first on Ryzen X3D processors with two halves. Everything is put back when the game ends, also after a crash. Idle cost: no measurable processor time, about 2 MB. Test: `test-gamemode.sh`.
- Feral GameMode, which nothing on FloppaOS ever started, stays installed for people who have `gamemoderun` in their launch options.
- Left out on purpose: another CPU scheduler (gains depend on the processor, can also cost FPS) and a page for FreeSync and tearing (KDE has both in Display Configuration).
- Living desktop: an entry of its own in the start menu and in System Settings, which switches it on and opens its styles.
- AMD graphics, Game Mode and Apps: a last line with maker, version and date.
- ModemManager (mobile modems with a SIM card) only starts on PCs that have one.

## 0.4.5 (2026-12-25)

- AMD graphics: the text on the screen is now called "Show the FSR version on screen" and says what to look for. It is switched in GE-Proton's own settings file (`user_settings.py`) instead of the session, so it works from the next start of the game. PCs that had it on in 0.4.4 need one last restart after turning it off.
- AMD graphics: says that games which already bring FSR 4 use the newer of the two versions, so they may look the same as before.

## 0.4.4 (2026-12-25)

- AMD graphics: compares the switches with what the running session has and says "Not active yet: restart the PC once" with a button. The game list says "installed" instead of "in place": only the text in the game (top left) shows that FSR 4 runs.

## 0.4.3 (2026-12-24)

- AMD graphics: list of the installed Steam games with the FSR they come with (by file names) and whether they get the newest one. Buttons: use the newest FSR for a game with its own Proton, and the Windows version for native Linux games, whose built-in FSR cannot be exchanged.
- FINALS DATA 1.5.1: the ranked board is loaded when the game starts, and the scoreboard is read in three strips at once.

## 0.4.2 (2026-12-24)

- Floppa Shot 1.2.2: a copied picture stays in the clipboard after the app closes, and the popup sits at the bottom right.
- More space for FloppaOS: no Windows start needed between two changes. "Scheduled for check" is only a mark that every change sets; the app now reads all tables of the drive itself and stops only at real errors or a Windows that is asleep. New button: Restart into Windows. Tested with several changes in a row, then checked by a real Windows.

## 0.4.1 (2026-12-24)

- AMD graphics: the card is recognised by its name (RX 9060 XT was "can't run FSR 4" because the driver calls its chip GFX1200). A card it does not know gets the switch too.

## 0.4.0 (2026-12-24)

- Left out: Spectacle (41 MB; Floppa Shot reads the screen through KWin itself) and Git (35 MB, new installations only). MangoHud with its Python parts (166 MB) is optional in "Apps"; PCs where a game, Steam or a config file uses it keep it. Details: `docs/removed-packages.md`.
- Solaar (76 MB of memory) only starts at login when a Logitech device is connected and has saved settings (`mouse-restore`).
- Start menu: test programs that only came along as parts of others are hidden (Qt Designer, vkcube, lstopo, mpv, ...). "Apps" no longer offers to uninstall parts that other programs need.
- File search indexes names only (`/etc/xdg/baloofilerc`); KDE's donation notice is off.
- Website: the top bar fits on phones; `tools/check_mobile.py` checks every page at phone sizes.
- Test: `install-test.yml` with `only=MEASURE` measures startup, memory and processes of an idle desktop. Before this version: 3.7 s from kernel to desktop login, 977 MB used, no processor use.

## 0.3.0 (2026-12-24)

- **AMD graphics** (System Settings, Connected Devices; `floppaos-amd`): card, Mesa version, whether the driver offers `VK_AMD_anti_lag` (built into Mesa since 26.3), and a switch for the newest FSR in Windows games. It installs the newest GE-Proton for Steam (checksum checked, always under one name), makes it the default for games without a choice of their own, sets `PROTON_FSR4_UPGRADE=1` and looks for a newer one every day. Off by default, everything is taken back when switched off, and nothing is put into the games' folders. Optional: FSR's own small text in the game that shows which version runs.

## 0.2.1 (2026-12-24)

- Start menu: with Windows on the PC, Restart opens a small menu: Restart, Restart into Windows, Restart to the boot menu. The last two count for one start (`restart-into`: UEFI BootNext, or a GRUB note in `/boot/grub/custom.cfg` and `grubenv`); FloppaOS stays the default. No password for whoever sits at the PC.
- Update FloppaOS: patch notes scroll, "Show details" only shows up when there is something to show, takes the place of the notes, and pacman's "[Y/n]" lines are left out.

## 0.2.0 (2026-12-24)

- Update FloppaOS asks for a restart only when a core part was updated (kernel, firmware, systemd, glibc, D-Bus, KWin, Plasma, Qt, Xwayland, PipeWire; list in `floppaos-restart-needed.hook`), and has a "Restart now" button then. Works for updates in a console too.
- Start menu: an orange dot on Restart until the PC has restarted.
- Update FloppaOS shows at most five news lines, so none is cut off.

## 0.1.9 (2026-12-24)

- System Settings: KDE's "User Feedback" page is left out (it would send usage data to KDE and was off). The library behind it stays, Plasma and Dolphin need it.
- Profile pictures: KDE's 57 pictures are left out (9 MB). "Change Avatar" keeps a file of your own, your letter on a color and a person on a color. New simple person icon, also on the login screen and in the start menu, where the picture was missing for people without one.
- FINALS DATA package brings `tesseract` (lobby ranks) and the sound parts of GStreamer. App 1.4.0: pop-ups no longer cut off at 125%, the game is found under Proton, the lock holds, Comp preset, ray tracing settings.
- Virtual PC test for apps that need the real desktop (`app-test.yml`).

## 0.1.8 (2026-12-24)

Versions are plain numbers from now on; "beta" is only for builds of the branch `beta` (`docs/beta.md`, not in use yet).

- **Living desktop** (`look/living-desktop`): time and PC numbers on the black desktop, as a wallpaper type. Four styles (Clock, Corner, Wander, Outline), color, size, brightness, place and numbers for each screen. Made for OLED: few soft pixels that move every minute. Reads and moves nothing while a game or maximized window covers it.
- Update FloppaOS downloads first and installs then. Arch's own worldwide servers come first in the list; a server that sends less than 200 KB in 40 seconds is left for the next one; the window shows the MB.
- Update FloppaOS: gives up after 45 seconds when a server does not answer (it could search for minutes); own icons for it and for Apps.
- **More space is much faster on full Windows drives:** its own build of `ntfsresize` (`packages/floppa-ntfsresize`) looks for free space 64 clusters at a time and copies up to 1 MiB at once. On a 300 GB test drive the search took 1.4 instead of 49 seconds; the result is byte for byte the same.
- **Apps show their own icons.** The Fluent icon theme redraws thousands of apps in its own style (Discord with a shadow around it); only its system icons stay (`tools/icon-own-apps.py`, `look/fluent-system-icons.txt`).
- Epic Games shows its logo in the taskbar instead of Wayland's: the start file is named like the window.
- Mouse settings: parts of a keyboard that count as a pointer (Wooting and others) are not listed any more (`packages/floppaos-mouse/keyboardparts.h`). Receivers of wireless mice stay.
- System Settings: the theme and the splash screen called FloppaOS have their own preview pictures, and choosing FloppaOS again also brings its splash screen back.
- More space: the start screen shows a percentage and the time left while FloppaOS moves. The window's bar no longer fills up while files are only counted.

- Floppa Shot 1.2.1, Floppad 1.1.1, Floppa Media 1.0.3, Task Manager 0.1.2: full-size taskbar icons.

## 0.1.7-preview (2026-12-24, update)

- **More space: the rehearsal no longer stops at files in very many pieces** ("Could not map attribute 0x80"): a false alarm of `ntfsresize --no-action`. The rehearsal is now the real move on a throwaway copy of the file system's tables.
- More space: its own icon instead of the icon theme's hard drive; the bar says that it counts all steps; no time estimate when the end of a step takes longer than it looked like.
- Floppa Browser 1.0.4: update button, Settings without Google leftovers, centred new tab page, full-size icon.
- Floppa Browser 1.0.3: about 290 MB smaller, Chrome import without Python.
- The installer shows FloppaOS's real version (it still said 0.1.4). It now comes from the file `VERSION`.
- **Installer: the ticks on the pages "Floppa games" and "Secure Boot" work again.** They were lost on the way to the installation, so the defaults were used (launcher yes, Wine no, Secure Boot no, no optional apps).
- `install-test.yml`: a whole installation of a private test image next to Windows, by hand before a release.

## 0.1.6-preview (2026-12-24, update)

- **Optional instead of preinstalled** (new installs): Floppa Studio, Floppa StreamChat, FINALS DATA. PCs that have them keep them. Tick boxes for them, Discord, Epic Games, Claude and LACT in the installer (installed at the first start with internet, `floppaos-chosen-apps.service`) and in "Apps".
- **Okular removed**: Floppa Browser opens PDF files (forms, text, drawing, printing).
- Building an update takes about half the time: the icon and theme package and the Mouse page are only rebuilt when they change.
- More space can use free space next to the Windows drive alone (Windows' own Shrink Volume), without touching Windows. It names the file when the rehearsal finds one that `ntfsresize` can't move.
- The version is shown in More space and Apps too.
- File manager: the installer's leftover drive FLOPPASETUP is hidden (More space deletes it), and Windows' drive is called "Windows drive".
- Windows drives: files in Downloads, Documents and other personal folders can be deleted and moved (Linux took Windows' "read-only" mark on these folders literally).
- More space locks the Windows drive while it works, so nothing can open it in between.
- More space shows its steps, a moving light, the running time and what the disk does; shutdown, restart and sleep are blocked while drives change.
- More space checks that the leftover drive is free before it changes anything; Settings lists it as "Partition size".
- Update FloppaOS waits while More space works, and tries again by itself when the update server is just being refreshed.

## 0.1.5-preview (2026-12-24, update)

The system's version now moves with updates, not only with new images: raise `VERSION` and add lines to
`packages/floppaos-common/news.txt`, and "Update FloppaOS" shows both.

- **Update FloppaOS** shows readable names instead of package names, and what is new.
- **Claude** in "Apps" (optional): the official desktop app (Linux beta), fetched from Anthropic with its signature checked, and kept up to date (`floppaos-claude`).
- Claude and Epic Games remember the sign-in: a password store that never asks for a password, started only with these apps.
- **KWrite and Kate are removed** by the update; Floppad is the text editor (`floppaos-setup` 2.2-2).
- **More space for FloppaOS** (start menu, System Settings): makes FloppaOS bigger and Windows smaller without reinstalling, and opens the Windows drive to delete files there (`floppaos-setup` 2.2, docs/more-space.md).
- **Epic Games** in "Apps" (optional): Epic's own launcher, their Linux preview, fetched from Epic at the first start (`floppaos-epic`).
- **GPU settings (LACT)** in "Apps" (optional): fan curve, clocks, voltage and power limit; stays as set after updates.
- Fixed: **Task Manager** on right-click was missing on most of the empty taskbar (KDE's app icons filled it, `floppaos-setup` 2.1-7).
- The taskbar's own menu says "Pin to taskbar" / "Unpin from taskbar" (`floppaos-look` 0.18).
- System Settings, Mouse: finds the mouse more reliably, and says why when DPI and polling rate are not available (`floppaos-mouse`).
- **Floppa Task Manager** 0.1.1: movable columns, a clear sort arrow, startup apps separated from system parts.
- Dual boot: Windows no longer shows the wrong time after FloppaOS ran (the hardware clock stays in local time).
- The FloppaOS logo on black while the desktop loads; faster animations; kwallet-pam and plasma-browser-integration removed (both unused).
- System Settings, Mouse: DPI and polling rate (with the maximum) for Logitech mice, on KDE's own page (new package floppaos-mouse, uses Solaar).
- Headset volume controls work (PipeWire sets the volume itself on USB headsets).
- Mouse acceleration is off by default; 1440p screens start at 125 % scaling.
- **Floppa Shot** has a tray icon with the same menu as on Windows, there from sign-in on (`floppaos-shot` 1.2.0).
- **Floppa Task Manager** is the task manager (right-click the taskbar, Ctrl+Shift+Esc); KDE's System Monitor is removed.
- **Apps**: a window in the start menu and System Settings to install (Steam, Discord and our apps in one click), see
  updates and uninstall, and "Uninstall" on right-click in the start menu.
- **Steam** is added by the update too (it was only in new installs).
- Floppa Shot on KDE takes the screenshot directly, without the delay.
- Now preinstalled, and added by the update: Floppa Launcher, FloppaChat, Floppa StreamChat, FINALS DATA, Floppa Studio (its Linux version is still a test version).
- Fixed: Floppa Browser's ad blocker did not load ("Failed to load extension") (`floppa-browser` 1.0.2-2).
- Fixed: Update FloppaOS said "Could not look for updates" on every PC (`fakeroot` was missing); it now shows the real reason when something fails (`floppaos-setup` 1.6).
- **Floppa Media** opens pictures, videos and music (`floppaos-media`); Gwenview and Haruna are removed.
- **KDE Wallet is off**: no more wallet window when the browser starts (`floppaos-defaults` 0.11).
- **Task Manager** when you right-click the empty part of the taskbar, or the start button (`floppaos-look` 0.15).
- **Floppa Browser** is the default browser (`floppa-browser` 1.0.2) and takes Firefox's place in the image.
- **Screenshots:** the capture screen goes properly full screen; it was squashed.
- **Update FloppaOS** is a window instead of a terminal (`floppaos-setup` 1.3): your version, whether updates are
  there, one button with a progress bar. Also listed in System Settings.
- **Floppa Launcher in the taskbar** has its own icon from the start, not a game controller (`floppaos-setup` 1.2). On
  an installed PC the launcher repairs it by itself from version 3.12.2 on. Its tray menu is the black one from Windows.
- **Floppa Shot** is the screenshot app (`floppaos-shot`): in the app list, on Print Screen and Win+Shift+S.
  Spectacle leaves the app list; it stays installed because Floppa Shot still reads the screen through it.
- **Floppad** (Floppa Notepad) is the text editor (`floppaos-notepad`) and opens text files; Kate is no longer in
  the image (on installed PCs it stays).
- **Sound:** a headset is picked over a microphone's headphone jack, a real microphone over a webcam's.
- **Dark mode** switch uses the FloppaOS theme, not Breeze Dark.
- **Floppa Setup** is one question about the Floppa Launcher (no more list of checks), comes once, and no longer
  opens in the live system (`floppaos-setup` 1.0).
- **Steam** is preinstalled from the next FloppaOS image on. On an installed PC: `sudo pacman -S steam`.
- The installed system records its FloppaOS version (`floppaos-common` 0.3): shown in About This System and by
  Update FloppaOS.
- **Update FloppaOS** in the start menu (`floppaos-setup` 0.9): searching for "update" finds it, and it updates the
  whole system in a terminal window.
- **FloppaOS Dual Boot 0.1.9:** a new screen while FloppaOS is prepared: the list of steps, which one runs, how long it
  has been running and how long it usually takes. No more bar standing at 0%. With Secure Boot on, the app now lists the steps to switch it off.
- **FloppaOS Dual Boot 0.1.8:** Windows checks the drive for file system errors before anything on it is changed, and
  the PC cannot fall asleep while the app works. Restore points in the way get a button too (it asks first), and the
  "page file is off" box now says that this step is done.
- **FloppaOS Dual Boot 0.1.7:** when the Windows change journal (`$UsnJrnl`) keeps Windows from making room, one button
  deletes it (no restart, none of your files; Windows makes a new one).
- **FloppaOS Dual Boot 0.1.6:** the app looks for a newer version at every start and updates itself.
- **FloppaOS Dual Boot 0.1.5:** when the page file or hibernation file keeps Windows from making room, one button turns them
  off and restarts the PC. The app turns them on again, exactly as they were, when FloppaOS is prepared.
- Planned: a **Task Manager** entry when you right-click the taskbar (today: Ctrl+Shift+Esc).

## 0.1.4-preview (2026-12-23)

`floppaos-0.1.4-preview-x86_64.iso`, SHA-256 `0497daa529c38824a0aed7f0cf2b2d8f7c3e7fad8e75a1c3978d098b7e9df134`.

- Smaller by about 365 MB: no Marvell firmware (79 MB) and no second web browser engine (287 MB, only used to add online
  accounts in System Settings). Details: `docs/removed-packages.md`.
- **FloppaOS Dual Boot 0.1.4** installs this version.
- The ISO build now checks that all packages fit together and that updates do not bring removed parts back.

## 0.1.3-preview (2026-12-22)

`floppaos-0.1.3-preview-x86_64.iso`, SHA-256 `2e85ae0b4d8a23567a7ddbf5a9234ed526f4297d99366e9c05dc0e7862f0742e`. Install-tested next to a stand-in Windows in QEMU: installs, both systems start.

- Installing is much faster: the installer unpacks the system with every processor core (`floppaunpack`).
- Smaller: rescue and network-analysis tools (nmap, vim, irssi, old VPN tools ...), NVIDIA firmware (only AMD graphics
  cards are supported so far), manuals for programmers and package documentation are no longer included. Full list: `docs/removed-packages.md`.

- **FloppaOS Dual Boot 0.1.3** (`dualboot/`): a Windows app that installs FloppaOS next to Windows without a USB stick,
  using this image. Its installer has no disk page and can only use the partition the app made.

## 0.1.2-preview (2026-11-22)

`floppaos-0.1.2-preview-x86_64.iso`, SHA-256 `cc8b7a65049658287ee78ceb5222e3b1b99740542ab3c9b758edc05b48f76a30`. Checked in QEMU: live system, installer welcome and "Before you start" pages.


- Says clearly everywhere that FloppaOS currently only supports AMD graphics cards (website, README, install
  guide, installer page "Before you start").
- The installer shows the right version (0.1.1-preview still said 0.1.0); release builds now stop when the
  installer's version does not match `VERSION` (`floppaos-installer` 0.15).
- Website footer: one "My sites" link instead of the list.

## 0.1.1-preview (2026-11-22)

`floppaos-0.1.1-preview-x86_64.iso`, SHA-256 `c5dd7bf773d651c41a0c4e20b5bb387637b052c51dde616632347e277a152f83`. Install-tested in QEMU: ends with "All done."


- Installer: the last step "Writing everything to the disk" (`floppaflush`, `floppaos-installer` 0.14) writes the
  new system's file system journal out before the final unmount. Fixes "Installation failed: Could not unmount
  the root of the target system" at the very end in slow virtual machines (the installed system was fine).
- Floppa Setup only installs the Floppa Launcher (and pins it). It no longer opens the launcher by itself, and the
  games are listed as optional, not as something to do; you pick them in the launcher (`floppaos-setup` 0.8).
- Source archive: copies from mirrors and Arch Linux's own archives when an upstream server fails.

## 0.1.0-preview (2026-11-22)

The first public image: `floppaos-0.1.0-preview-x86_64.iso`, SHA-256 `5c9f73e2d8cc2b2df71dd8c470cb047fef37c6a86b5079115e7112d1c1738e6b`, from
[floppaos.pages.dev](https://floppaos.pages.dev/#download). Everything below was built and tested in virtual
machines (November 2026). Nothing has been installed on real hardware yet (Phase 6); the full 0.1.0 comes
after that. No warranty: a free hobby project by one person, install at your own risk, back up your files first.

### Release
- Release builds (`iso` with "release"), downloads from floppaos.pages.dev/download/ (R2, `functions/download/`),
  the source code of every copyleft package in the release `sources-0.1.0-preview` and the written offer
  (`docs/source-code.md`), published by the `release` workflow.

### Desktop look
- FloppaOS logo: an orange caracal head (the Floppa cat), on the start button, in the installer and on the
  boot screen.
- Windows 11 style taskbar: start button far left, pinned and open apps next to it,
  tray and a small clock (time with seconds over the date) on the right; solid black.
- Pure-black (OLED) colours, background, lock screen and login screen; no night-light tint; no splash screen.
- **FloppaOS Start**, a Windows 11 style start menu: search, pinned apps, "All apps", recent documents, user
  and power buttons. Opens with the start button and the Windows key.
- Windows shortcuts: Win (menu), Win+E, Win+D, Win+L, Win+V, Win+., Win+I, Win+R, Win+Tab,
  Ctrl+Shift+Esc (System Monitor), Print (Spectacle).
- Window decoration, icons, cursors and Plasma style from open-source projects (see `CREDITS.md`); icons of
  Microsoft products and other systems' logos removed.
- Icons: Fluent (its own drawings in a Windows 11-like style), in a dark variant for the black desktop.
- Each theme part comes straight from its own project (Willow, WinSur, Utterly-Round, Fluent) at a pinned,
  reviewed commit; the FloppaOS Black colours are KDE's Breeze Dark with black backgrounds
  (`floppaos-theme-parts` 0.5, `floppaos-look` 0.11).
- `install.sh` / `uninstall.sh` (Setup Pack, no admin rights), or the `floppaos-look` package.
- Setup Pack tested on the CachyOS live system (2026-11-22, Plasma 6.7.4). Fixed there: setting Win+Tab no
  longer crashes the window manager (KDE Frameworks up to 6.29 read every shortcut as exactly four numbers;
  `floppaos-look` 0.12); `install.sh` offers kdialog when it is missing, as on the CachyOS live system (one
  `pacman -Syu`); `look/login-screen.sh` only changes the login screen that is installed.

### Secure Boot
- New installer page **Secure Boot**: one tick box, and FloppaOS starts with Secure Boot on, next to Windows. A
  Microsoft-signed shim (Fedora's) starts GRUB; GRUB and the kernels are signed with a key made on the PC, which
  is confirmed once on a blue screen at the next start with an 8-digit code. Kernel and GRUB updates are signed
  automatically. A reminder after login shows the code until it is done. `floppaos-secureboot` sets it up on an
  installed FloppaOS too (`secureboot/README.md`). The USB stick itself still needs Secure Boot off.

### Floppa Setup
- Opens at first login until the Floppa Launcher is installed: checks the Floppa servers, the launcher, each
  game, that F2 is free for FloppaNet, and the graphics driver.
- Installs the launcher (SHA256-checked), pins it to the taskbar and opens it; optional "Install Wine".
- After the FloppaOS installer: does at the new user's first login what was ticked on the installer's
  "Floppa games" page, without asking again (offline it tries again at the next login), with a short
  "Floppa Setup" notification.
- Without a working kdialog (missing, or installed without updating the system) it no longer stays silent:
  a notification says how to get it (`floppaos-setup` 0.6).

### Website
- floppaos.pages.dev: the no-warranty notice in the download section and in "Good to know", a legal imprint
  link and its own privacy policy page (`/datenschutz/`, German with an English summary). `/etc/os-release`
  points to the website, the bug tracker and the privacy policy.

### FloppaOS PC check
- New: one text file with what works on this PC: graphics driver and Vulkan, screens (refresh rate, VRR, HDR),
  sound, Wi-Fi, Bluetooth, game controllers, Secure Boot, kernel errors. Read-only; no serial numbers or network
  addresses. On the live desktop of the ISO (for trying FloppaOS from the USB stick), in the start menu, and in
  the Setup Pack (`floppaos-setup` 0.7).

### FloppaOS ISO (Arch Linux based)
- Live desktop with "Install FloppaOS"; Calamares 3.4.3 installer with FloppaOS branding and dark pages.
- Installer page "Before you start", right after the welcome page: no warranty, installing is at your own
  risk, back up your files first (`floppaos-installer` 0.13). The installer calls itself "FloppaOS 0.1.0 preview".
- Installer page "Floppa games": tick boxes for the Floppa Launcher, pinning it to the taskbar and Wine
  (Floppa Setup does them at the first login; nothing is downloaded during the installation).
- The "Disks & Devices" pop-up no longer opens by itself while the installer works on the disk.
- The installer builds the boot image once instead of twice (faster install).
- Plasma Login Manager; installed systems call themselves FloppaOS (`/etc/os-release`, `/etc/lsb-release`,
  boot menus).
- Boot like Windows: the computer maker's logo with a spinner and the FloppaOS mark below; no boot menu when
  FloppaOS is the only system (press Esc during start to see it). Next to Windows: a black "Choose an
  operating system" menu with the FloppaOS logo.
- Everyday KDE apps (Dolphin, Firefox, Konsole, Kate, KCalc, Gwenview, Okular, Haruna, Spectacle, Ark,
  System Monitor, Info Center), Bluetooth, power profiles.
- Gaming set: MangoHud (64/32-bit), gamescope, GameMode (users join the `gamemode` group), Vulkan tools,
  zram swap.
- Built by GitHub Actions; downloads from a private Cloudflare R2 bucket (newest 3 kept).
- Updates for FloppaOS's own packages, ready but switched off until the signing key exists: the packages
  workflow signs them and publishes a pacman repository on the release `packages-x86_64`; the ISO then adds
  that repository and the `floppaos-keyring` package (`keyring/README.md`).

### Known issues
- Do not start games in the VirtualBox VM: it crashed VirtualBox (2026-11-21). Games are tested on real
  hardware later.
- "Next to Windows" was tested with a stand-in Windows disk in a VM, not with real Windows yet.
- 0.1.0-preview: in a very slow VM (no hardware acceleration) the installer can end with "Could not unmount the
  root of the target system" although everything was written; the system starts normally. Fixed after the
  preview: the installer step "Writing everything to the disk" (`floppaflush`, `floppaos-installer` 0.14).
