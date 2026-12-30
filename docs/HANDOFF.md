# Handoff, 25 December 2026

Everything planned is released (FloppaOS 0.6.44, public image 0.6.44, Dual Boot 0.1.19, Floppa Studio 0.8.8, Floppa Cut 0.3.0, FINALS DATA 1.11.1 at finals-data.app).
Floppa Shot 1.2.2 was checked in the installed FloppaOS (`install-test.yml`, `only=MEASURE`). Only a real PC with the game can show:

- Done 25 December: THE FINALS on Kian's RX 9060 XT shows `FSR4 UPSCALE 4.1.1 DRS 1.50X SOURCE: LOCAL`, so FSR 4 runs. Not known: whether
  that is the game's own FSR 4 or the one GE-Proton brings (the newer one wins).
- AMD graphics 0.4.5: turning "Show the FSR version on screen" off and on on the real PC (first time off needs one restart).
- FINALS DATA: how long lobby ranks take now; the app's log has "lobby ranks: ... ms" for every reading.

- Game Mode, Network (0.6.23, `gamenet.rs`): on the real PC with a game and a stream: does the page show the stream's Mbit/s, does Discord voice stay clean, is `tc qdisc` normal again after the game? Wi-Fi is not tested on a real card.
- Game Mode 0.5.0 (`gamemode.rs`): on the real PC with a game running, System Settings, Game Mode shows which parts are on; the
  video memory part needs a kernel with the dmem controller. Log: `journalctl -u floppaos-gamemode`.
- FINALS DATA 1.6.0: does the rebuilt tray menu work on KDE 6.8 (tested on KWin 5.27 only)? Its log says why the menu closed. The
  Floppa Launcher and Floppa StreamChat have the old menu code (`traymenu_linux.rs`): copy the new one when it works.

- **Fans, Lights, Desktop icons, Taskbar (0.6.59, 30 December)**: `fans.rs`, `lights.rs`, `desktop-icons.rs`, `taskbar_look.rs` in floppaos-setup, pages in
  floppaos-settings. Only pretend hardware so far. On the real PC: does Fans list the mainboard's fans (a chip without a driver shows nothing), does "Find"
  spin the right one, does the card go back to its own curve with "BIOS", does Lights find the RGB parts. Logs: `journalctl -u floppaos-fans`.

- **Floppa Beats (30 December)**: optional app `floppaos-beats`, made like `floppaos-cut` (Apps, installer sets and single apps, sound panel name). The
  package takes the newest build from floppabeats.pages.dev, so **that site must be online before the packages are built**: without its `version.json` the
  whole package run stops. `floppa-beats.xml` makes `.fbeat` files open with it. Not yet seen in an installed FloppaOS.

- **Bluetooth menu (0.6.65)**: on the real PC: add and connect a headset, battery, music and call mode, a controller, a phone (its music, files, internet). Lab with pretend chips: `tools/btlab`.
- **Game Mode 0.6.63**: on the real PC with a game and a stream: are voice and stream still sorted right on the page, is `/sys/fs/cgroup/system.slice/cpu.weight` 10 during the game and 100 after it? Ideas that wait for Kian's yes: end of docs/game-mode-speed.md.

THE FINALS has no Linux version and Embark does not plan one, so its FSR can only be raised through Proton.

- **Public since 29 December: image 0.6.44 and Dual Boot 0.1.19 (new installer).** Before: 0.6.28 and 0.1.18. 0.1.16 on makes the Windows drive smaller in steps (`dualboot/app/src/shrink.rs`, report YPCBZW). v0.6.0 and v0.6.11 stayed drafts on GitHub.
- **System Settings is our own build** (`packages/floppaos-settings`: `own.py` changes KDE's source, folders `home power mic gamemode fortnite about` are our pages, C++ and QML, each with a `test.py`; `amd update apps numbers space` share the engine in `tool/`: a page file `page.qml.in` each, and the programs `floppaos-amd`, `-update`, `-apps`, `-numbers`, `-space` in floppaos-setup answer in JSON). No window of its own is left. KDE's Users page and others are still KDE's. Branch `look` takes pictures of the real settings window.
- Public since 25 December: image 0.6.0 and Dual Boot 0.1.15 (moves `$Mft` out of the way, shows the graphics card, button for updates). Windows Defender deleted 0.1.12 on one PC; `defender-check.yml` (branch `defender-check`) finds nothing. Signing: SignPath Foundation, not applied for yet. The GitHub release page v0.6.0 is a draft until Kian publishes it (text: `docs/releases/0.6.0.md`).
- **Problem reports (Dual Boot 0.1.15).** People can send one with a button. They are in the private R2 bucket `floppaos-iso`, folder `reports/<day>/<number>.txt`, 30 days. Read them with the Cloudflare tools when somebody names a number.
- **Floppa Files network drives and phones (0.6.3)** go through gvfs (`src/plat/net.rs` there, `tools/net-test.sh`). Phones were never tried with a real
  one. Dolphin went with 0.6.19 (Ark went with 0.6.12: Files 0.1.8 is the program for packed files).
- **Tuning (0.6.26).** Five named levels (Ultra efficient, Efficient, Recommended, Overclocked, Maximum; `RX_9000`, `RTX`, `RTX_50` in `gamemode.rs`),
  kept in `/var/lib/floppaos-gamemode/stage*`. It never lowers itself after a crash (Kian: full power stays). NVIDIA goes through NVML. **Not yet seen on a real NVIDIA card.**
- **Settings pages fit the window (0.6.28).** They only ever get smaller until the window changes its size (`refit`, `tighten`); `tool/fit.py` tests it.
- **Fortnite mode (0.6.2).** `packages/floppaos-setup/fortnite.rs` (tool), `floppaos-fortnite` (page), package `floppaos-fortnite` (Fedora's signed
  kernel and GRUB, unchanged). Secure Boot on = Fortnite mode, off = the normal start menu. Tested in a virtual PC (`fortnite-test.yml`); **not yet
  seen: Fortnite itself accepting it on a real PC.** The workflow tries Fedora's newest kernel every Monday and puts it on the branch
  `fortnite-kernel` when it starts: merge that. NVIDIA (0.6.22): package `floppaos-fortnite-nvidia`, Ubuntu's kernel, shim, GRUB and NVIDIA's open
  modules, all signed by Canonical. Ubuntu's GRUB reads its menu only from `EFI/ubuntu`. The driver's libraries in the same version lie in
  `/usr/share/floppaos-fortnite` and go over `/usr/lib` as an overlay in Fortnite mode only (`driver`), so `/usr/lib` is read-only there and updates are
  refused. Newer one: `tools/fortnite-kernel-nvidia.py`, Mondays on the branch `fortnite-kernel-nvidia`. **No real NVIDIA card seen yet.**
- **DLSS (0.6.21).** `floppaos-amd` does for RTX cards what it does for FSR: GE-Proton with `PROTON_ENABLE_NGX_UPDATER=1` (`dlss` in its state file).
- **Reports from System Settings (0.6.21).** `packages/floppaos-setup/report`, button `Report` in `tool/look.qml.in`; same place as Dual Boot's (below).
- **NVIDIA (0.6.0).** The image carries the driver's packages (`iso/build.sh`, 465 MB, `/usr/share/floppaos/nvidia`), the installer
  installs them when there is a card (`installer/target-cleanup.sh`, `nvidia-driver --from`); `floppaunpack` leaves them out on other
  PCs. Cards put in later: `floppaos-nvidia.service` with internet. Secure Boot: Arch's kernel loads unsigned modules (no
  MODULE_SIG_FORCE, no automatic lockdown), so the driver should work with it; not tried. The graphics page, Game Mode (NVML), the PC check and
  the Windows app know NVIDIA. Tested in `iso.yml` with a pretend RTX 4060 and the real packages. **No real NVIDIA card seen yet.**
  To release: branch `release-0.6.0` has README, website, guide, llms.txt and release notes ready; it needs the public image's
  checksum. Before that: one real card (PC check report, a game, sleep and wake up). Later: VRR / HDR, the graphics page's DLSS, cards before GTX 16.
- Floppa Files (0.5.10): `packages/floppaos-files`, source and website in the repo `floppa-files`, folder `app` (its README says how to release). Default for folders: `packages/floppaos-notepad/mimeapps.list`; taskbar and Win+E for existing users: `floppaos-user-defaults`, `files-1`.
