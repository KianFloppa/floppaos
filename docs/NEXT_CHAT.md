# For the next chat (2 January 2027)

**2 January 2027: 0.7.15 is online** (CHANGELOG.md), all 51 packages checked against the list.
- Icon colors: any background for all our apps, logos included (`icon-color.rs`). `floppaos-icons.path` gives newly installed apps the look; `icon-color --apply` takes 2 ms when nothing is new.
- Tray: our apps send a fixed picture, so the tray's core shows their icon from the theme instead (`ours` in `core/src/item.rs`; a new app of ours with a tray icon goes in that list) and finds their red or yellow dot in the picture (`picture::sign`).
- Clipboard: a file that came with a question for an already replaced copy stayed in the queue and shifted every paste after it. A source is now answered until the window manager says `delete_id`. "cancelled" can come twice, and a second "destroy" ends the program.
- Floppa Studio 0.9.8 and Floppa Browser 1.0.9 for Linux were published on 2 January in the evening. Next for the browser (Kian asked for another debloat, then to release first): floppa-browser `docs/PLAN.md`, "Measured 2027-01-02": 82 languages are 77 MB, and our new tab page keeps the processor awake.
- Commits only as KianFloppa, no co-author lines (docs of floppa-studio).

**1 January 2027, 23:05: 0.7.14 is online** (CHANGELOG.md). Icon colors (`packages/floppaos-setup/icon-color.rs`, page `floppaos-settings/icons`), KDE's search pages gone, all packs called "Floppa", FPS measuring only in the terminal (`floppaos-fps-test`, `keep`, `forget`), our AMD driver paused (docs/graphics-driver.md, site/driver/).
- KDE's image element does not redraw when a drawing changes: taskbar and start menu listen for `org.kde.KIconLoader.iconChanged` and make theirs anew (`iconsNew`). Other open windows follow when opened again.
- `settings-test.yml` (tools/desktoplab/settings.sh): System Settings in a real Plasma, with pictures. Small thing left: the preview on "Icon colors" shows a question mark for an app of ours that was uninstalled.
- Kian wants no measuring and no buttons for tests in the settings, and short plain words about what a page does. Next ideas: the clock's seconds, `fd-shell`. After a match he may send the lines "Other programs on the graphics card" from Game Mode.

**1 January, 19:00: 0.7.12 is online**, and every version since 0.7.7 (CHANGELOG.md). No branch of them waits.
- 0.7.11 brought `floppaos-radv`, an optional faster build of AMD's driver (docs/graphics-driver.md). Kian has not tried it in a game yet.
- 0.7.12: Floppa Fetch (docs/parts/fetch.md), Win+R opens the start menu, tools for the terminal removed (docs/removed-packages.md).
- Floppa Fetch has its own public repo since 1 January, 22:20: `KianFloppa/floppa-fetch`, 0.2.0 is released for x86_64 and ARM. Change it there first, then copy `src` and `tests` into `packages/floppaos-fetch/core` (`tests/systems.rs` is newer there: the free space of the drive does not count any more). Release: version in Cargo.toml, CHANGELOG.md, push, then run the workflow `release` by hand.
- The public page (README.md) says plainly what is ours and what is KDE's. Keep it true when a part changes, and claim no FPS that were not measured.
- His internet was gone for half a minute to two minutes on 30 December 04:26, 31 December 07:21 and 1 January 17:05. Wi-Fi and router answered all the time: the cause is behind the PC (FRITZ!Box, System, Events).
- FloppaStreamChat, branch `gpu-quiet`: less drawing during a game, pushed, not released and not tried on a real desktop.
- A test that passes can still be wrong: menu.sh "proved" Win+R while Spectacle took the key. Look at the pictures too.

**1 January 2027, 21:30: 0.7.13 is online**, all 52 packages checked against the list. Nothing waits on `taskbar-0.7.13`, `release-0.7.13`, `front-0.7.13`, `save/wt-front` or `save/wt-taskbar`; `move-lab` and the `keys-` branches were only for tests.
- The bug that held it up: an app that starts takes the keyboard from Plasma, and then Qt Quick cancels the mouse in all of Plasma's windows (`QGuiApplication::applicationStateChanged`, not only the window's own event). `Tasks::holdOn` goes by the window's mouse events from there on. Only `move.sh` in a real Plasma shows it, `test-move.py` alone did not.
- Trial builds of all packages take about 25 minutes (floppaos-radv), the publishing one 5.
- Measured on `compare-0.7.13` (runs 53175667975 and 53175785315, virtual PC, 5 starts each, twice), Arch with KDE and FloppaOS: switched on until the desktop 15.4 and 11.7 s (slower runner 19.6 and 14.1), memory at rest 701 and 643 MB, files open in 0.76 and 0.29 s, terminal 0.58 and 0.28 s. Worse: 257 to 261 wake-ups a second against 102. That is the clock's seconds: without them 105 and 96, with them 265 and 260. 0.36 s of processor time a minute with them, 0.11 without.
- (Done in 0.7.14) A colour picker for our icons. 18 drawings use one orange (#e06c4c) on one tile (#24262b), so a small Rust program can write coloured copies into the user's own hicolor folder. He has seen a preview; not built.
- Next ideas: the clock's seconds (see above), `fd-shell`.

**31 December, 07:00: 0.7.3 is online** (0.7.2: own menu of the taskbar, page Taskbar with Repair; 0.7.3: start menu of our own, `packages/floppaos-startmenu`, look/start-menu is gone; website with pictures, comparison and numbers). Next, on branch `fd-shell` (docs/floppa-shell.md): merge main into it, then the panels (step 3). The start menu's core speaks lines of JSON, so Floppa Shell can use it as it is.
Still KDE's windows: "Enter Edit Mode" and "Desktop and wallpaper" on the desktop's own menu, lock, login and logout screens, password prompt, "Open file", some pages of the settings. Pictures for the website: site-shots.yml (they are in the log as "PNG name data"). Tests: menu-test.yml (menus and start menu in a real Plasma), `test-panel.py` of each part runs on Ubuntu too.
What is ours, counted on 31 December (audit.yml, lines "PKG"): 28 of 45 parts that can be seen, 28 of 924 packages plus 8 changed ones, 103 MB of 5 GB. Kian was asked: a line "Everything else" under RAM and VRAM of the living desktop?

**31 December, 01:05: 0.7.0 (Floppa Desktop) is online.** 0.7.1 has: PC check in Rust (no Python of ours is left on an installed PC), kaccess and gmenudbusmenuproxy off (8 MB). Waits for Kian: does 0.7.0 work on his PC (Steam icons, Discord, OBS, two monitors, mouse battery, USB sticks), and the result of `sudo floppaos-fps-test`. Reports: docs/parts/.

Read this first, then docs/HANDOFF.md. Kian switches between accounts; everything is on GitHub.

## Online
- FloppaOS 0.6.67: tab limits count after every start of the browser (before, about 1 start in 10 to 20 had none). 0.6.66: notifications of our own.
- Calculator and Terminal have one home now: KianFloppa/floppa-calculator and floppa-terminal, branch `main` (site, release job, Cloudflare Pages). Release: raise `version` in Cargo.toml,
  one line into `RELEASE`, push. The program files of 0.1.0 stay in this repo's releases; from the next version on `_redirects` and the two PKGBUILDs point to the own repos' releases.
  The new release job has not run yet: look at it at the first release.
- Floppa Beats is still the branch `floppa-beats` of this repo.

## In work: 0.6.68, branch `solaar-out`: Logitech mice without Solaar
`packages/floppaos-mouse/logitech.rs`, tested with a pretend receiver and mouse (`tools/mouselab`). When its packages run is green: fast-forward exactly that commit to `main`.
The program that updates is replaced during the update, so Solaar itself goes away with the update after it.

## Next
- docs/kde-parts.md: what is still KDE's, and the order.
- A new install image: 0.6.44 is the newest, so new installs get everything above only with their first update. Private build first (`iso`), then `install-test`. This kind of session may not
  make GitHub releases itself.

## Labs
`tools/limitslab` (real Chromium, 140 starts), `tools/mouselab`, `tools/btlab`. quick-test has four parts now. Its check "which app uses the most" needs more than 50 KB/s from GitHub's runner: when only that
fails, run it again.

## Only Kian can test (nothing here has seen his real PC)
Fans, lights, network menu with his Wi-Fi, microphone level, Bluetooth with real devices, media player with a real browser, clock kept his settings, notifications, a Logitech mouse, Game Mode with a real
game (`/sys/fs/cgroup/system.slice/cpu.weight` is 10 during the game, 100 after).

## Waits for his yes, ask one at a time, in simple words
Four FPS ideas, none built, none measured: end of docs/game-mode-speed.md. Floppa Cut's website says open source, but its repo is private.

## Waits for others
FloppaBot on YouTube (he types `!commands` while live, then TESTING=False), FINALS DATA Twitch extension 0.0.1 in review (then release it and hand in 0.2.0).

## Not started
VST/CLAP plugins, recording and automation in Floppa Beats.
