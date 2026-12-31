# For the next chat (30 December 2026, about 10:30)

**31 December, 01:05: 0.7.0 (Floppa Desktop) is online.** Branch `rust-next`, tested, not released: PC check in Rust (no Python of ours is left on an installed PC), kaccess and gmenudbusmenuproxy off (8 MB). It goes out with the next update. Waits for Kian: does 0.7.0 work on his PC (Steam icons, Discord, OBS, two monitors, mouse battery, USB sticks), and the result of `sudo floppaos-fps-test`. Reports: docs/parts/.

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
