# For the next chat (30 December 2026, about 9:20)

Read this first, then docs/HANDOFF.md. Kian switches between accounts; everything is on GitHub.

## Online
- FloppaOS 0.6.65: fans, lights, desktop icons, taskbar settings (0.6.59), Floppa Beats as optional app (0.6.60), network menu (0.6.61), microphone level (0.6.62),
  Game Mode (0.6.63), Terminal and Calculator (0.6.64), Bluetooth menu, media player, Music on the living desktop, clock and calendar (0.6.65).
- Websites: floppabeats, floppacalculator, floppaterminal (.pages.dev), all three in "My tools" of kianfloppa-site. FloppaBot is launched.

## 0.6.66 (notifications of our own) is out, `main` is free
Published 2026-12-30 at 9:41 (commit 60324fc), checked in the package list and on the changelog page. The old chat pushes nothing any more.
- Floppa Cut in the package list is still 0.4.6. 0.5.0 comes with the next packages build.
- quick-test on `main` can fail at "the notifications: list, popups, sign" and run into its 10 minutes: only the test (qt6-svg missing, too many checks
  in one part). Fixed on `after66`, merge that with the next release.
- kill-test sometimes fails at "the tab is gone / 0 MB" (browser test): known, older than all of this.

## Where the code of the new apps is
- Floppa Beats: branch `floppa-beats` of this repo. Release: raise `version` in Cargo.toml, one line into `RELEASE`, push.
- Calculator and Terminal: what is ONLINE comes from the branches `floppa-calculator` and `floppa-terminal` of this repo (Cloudflare Pages is connected to them, releases have
  the tags floppa-calculator-..., floppa-terminal-...). There are also own repos KianFloppa/floppa-calculator and floppa-terminal with the same code (fix for Windows is in both).
  To do: make the own repos the only home (move site and release job, connect Pages, change `_redirects` and the two PKGBUILDs), so that nobody edits the wrong one.
- Floppa Cut 0.5.0 (keyframes, crop, colors, recording) is on `main` of floppa-cut but not released yet; another chat works on it. FloppaOS takes it by itself at its next build.
- Floppa Cut's website says open source, but its repo is private: Kian has to decide, then check it for private things first.

## Only Kian can test (nothing here has seen his real PC)
Fans, lights, new network menu with his Wi-Fi, microphone level, Bluetooth with real devices, media player with a real browser, clock kept his settings, Game Mode with a real game
(`/sys/fs/cgroup/system.slice/cpu.weight` is 10 during the game, 100 after).

## Waits for his yes, ask one at a time, in simple words
Four FPS ideas, none built, none measured: end of docs/game-mode-speed.md.

## Waits for others
FloppaBot on YouTube (he types `!commands` while live, then TESTING=False), FINALS DATA Twitch extension 0.0.1 in review (then release it and hand in 0.2.0).

## Not started
VST/CLAP plugins, recording and automation in Floppa Beats. A new install image: 0.6.44 is the newest, so new installs get everything above only with their first update.
