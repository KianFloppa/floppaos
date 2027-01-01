# For the next chat (30 December 2026, about 10:30)

**1 January 2027: branch `taskbar-order` is 0.7.4, ready for `main`, waits for Kian's yes:** parts of the taskbar stood in the wrong order after "Put everything back" (panel-test failed on main in 3 of 5 runs, with it 0 of 5: Qt's sort mixes parts that have no place yet), and the daily packages run failed because floppaos-startmenu had no cmake. When its packages run is green: fast-forward exactly that commit to `main`.

**1 January 2027, later: branch `fd-shell`, steps 4 and 5 (wallpaper, icons, living desktop, start menu) are done,** see docs/floppa-shell.md. Next: what is missing in step 3, then step 6 (Windows key and other shortcuts, lock screen, D-Bus names, package, change-over). 0.7.4 is online. 0.7.5 (Game Mode searches for FPS, `gamemode-extra`) and 0.7.6 (`quiet-services`: networkd, homed, nsresourced off) are online. Kian wants no more FPS tests. Looked at and left: kded's parts bring nothing when unloaded (37 MB stay), GTK's portal (19 MB with gvfs) starts again also with `Settings=kde` and `Lockdown=none`.
**1 January 2027: branch `fd-shell`, step 3 of docs/floppa-shell.md, first half done:** signs and panels run without plasmashell. Next: what is listed there under "Missing in step 3", then step 4 (wallpaper and desktop icons). Nothing of it is on `main`.
Try it: image `fdlab` (behind a proxy: put its certificate into the image), `docker run -d --name sh --network host --privileged -v REPO:/repo -v /somewhere:/t fdlab sleep infinity`, in it as root `rm -f /dev/udmabuf; setcap -r /usr/bin/kwin_wayland; mkdir -m 777 /out; dbus-daemon --system --fork`,
`tools/desktoplab/small/build.sh all`, then as `b` `tools/desktoplab/small/panels.sh`.
Kian's PC, looked at on 1 January: 0.7.3 is installed, all eight parts of Floppa Desktop are "proven" there (ran a minute without a failure), none was switched back. He has not run `sudo floppaos-fps-test` yet.

**31 December, 07:00: 0.7.3 is online** (0.7.2: own menu of the taskbar, page Taskbar with Repair; 0.7.3: start menu of our own, `packages/floppaos-startmenu`, look/start-menu is gone; website with pictures, comparison and numbers). Next, on branch `fd-shell` (docs/floppa-shell.md): merge main into it, then the panels (step 3). The start menu's core speaks lines of JSON, so Floppa Shell can use it as it is.
Still KDE's windows: "Enter Edit Mode" and "Desktop and wallpaper" on the desktop's own menu, lock, login and logout screens, password prompt, "Open file", some pages of the settings. Pictures for the website: site-shots.yml (they are in the log as "PNG name data"). Tests: menu-test.yml (menus and start menu in a real Plasma), `test-panel.py` of each part runs on Ubuntu too.
What is ours, counted on 31 December (audit.yml, lines "PKG"): 28 of 45 parts that can be seen, 28 of 924 packages plus 8 changed ones, 103 MB of 5 GB. Kian was asked: a line "Everything else" under RAM and VRAM of the living desktop?

**31 December, 01:05: 0.7.0 (Floppa Desktop) is online.** 0.7.1 has: PC check in Rust (no Python of ours is left on an installed PC), kaccess and gmenudbusmenuproxy off (8 MB). Waits for Kian: does 0.7.0 work on his PC (Steam icons, Discord, OBS, two monitors, mouse battery, USB sticks), and the result of `sudo floppaos-fps-test`. Reports: docs/parts/.

**Main work now: `docs/floppa-shell.md`, branch `fd-shell`** (the taskbar without Plasma; the trial needs 12 MB instead of 300). Next is step 1 there.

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
