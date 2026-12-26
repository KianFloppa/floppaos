# Handoff, 25 December 2026

Everything planned is released (FloppaOS 0.6.11, public image 0.6.11, Dual Boot 0.1.17, Floppa Files 0.1.7, FINALS DATA 1.9.0).
Floppa Shot 1.2.2 was checked in the installed FloppaOS (`install-test.yml`, `only=MEASURE`). Only a real PC with the game can show:

- Done 25 December: THE FINALS on Kian's RX 9060 XT shows `FSR4 UPSCALE 4.1.1 DRS 1.50X SOURCE: LOCAL`, so FSR 4 runs. Not known: whether
  that is the game's own FSR 4 or the one GE-Proton brings (the newer one wins).
- AMD graphics 0.4.5: turning "Show the FSR version on screen" off and on on the real PC (first time off needs one restart).
- FINALS DATA: how long lobby ranks take now; the app's log has "lobby ranks: ... ms" for every reading.

- Game Mode 0.5.0 (`gamemode.rs`): on the real PC with a game running, System Settings, Game Mode shows which parts are on; the
  video memory part needs a kernel with the dmem controller. Log: `journalctl -u floppaos-gamemode`.
- FINALS DATA 1.6.0: does the rebuilt tray menu work on KDE 6.8 (tested on KWin 5.27 only)? Its log says why the menu closed. The
  Floppa Launcher and Floppa StreamChat have the old menu code (`traymenu_linux.rs`): copy the new one when it works.

THE FINALS has no Linux version and Embark does not plan one, so its FSR can only be raised through Proton.

- **Public since 26 December: image 0.6.11 and Dual Boot 0.1.17.** 0.1.16 on makes the Windows drive smaller in steps (`dualboot/app/src/shrink.rs`, report YPCBZW). The GitHub releases v0.6.0 and v0.6.11 are drafts until Kian publishes them (`release.yml`).
- **System Settings is our own build** (`packages/floppaos-settings`: `own.py` changes KDE's source, folders `home power mic gamemode fortnite about` are our pages, C++ and QML, each with a `test.py`; `amd update apps numbers` share the engine in `tool/`: a page file `page.qml.in` each, and the programs `floppaos-amd`, `-update`, `-apps`, `-numbers` in floppaos-setup answer in JSON). Still a window of its own: More space (`floppaos-space`), because it opens by itself after the restart in the middle of its work. KDE's Users page and others are still KDE's. Branch `look` takes pictures of the real settings window.
- Public since 25 December: image 0.6.0 and Dual Boot 0.1.15 (moves `$Mft` out of the way, shows the graphics card, button for updates). Windows Defender deleted 0.1.12 on one PC; `defender-check.yml` (branch `defender-check`) finds nothing. Signing: SignPath Foundation, not applied for yet. The GitHub release page v0.6.0 is a draft until Kian publishes it (text: `docs/releases/0.6.0.md`).
- **Problem reports (Dual Boot 0.1.15).** People can send one with a button. They are in the private R2 bucket `floppaos-iso`, folder `reports/<day>/<number>.txt`, 30 days. Read them with the Cloudflare tools when somebody names a number.
- **Floppa Files network drives and phones (0.6.3)** go through gvfs (`src/plat/net.rs` there, `tools/net-test.sh`). Phones were never tried with a real
  one. Next: when that works, Dolphin can go too (Ark went with 0.6.12: Files 0.1.8 is the program for packed files).
- **Tuning (0.6.12).** `gamemode.rs` never lowers itself after a crash any more (Kian: full power stays). Steps 0 to 12, 5 is Full speed, kept in
  `/var/lib/floppaos-gamemode/level`; the last crash is in `crashed-at`. The steps above 5 and the memory (`m 1`) were only tested on a pretend card.
- **Fortnite mode (0.6.2).** `packages/floppaos-setup/fortnite` (tool), `floppaos-fortnite` (page), package `floppaos-fortnite` (Fedora's signed
  kernel and GRUB, unchanged). Secure Boot on = Fortnite mode, off = the normal start menu. Tested in a virtual PC (`fortnite-test.yml`); **not yet
  seen: Fortnite itself accepting it on a real PC.** The workflow tries Fedora's newest kernel every Monday and puts it on the branch
  `fortnite-kernel` when it starts: merge that. NVIDIA: refused for now (Fedora's kernel has no signed driver).
- **NVIDIA (0.6.0).** The image carries the driver's packages (`iso/build.sh`, 465 MB, `/usr/share/floppaos/nvidia`), the installer
  installs them when there is a card (`installer/target-cleanup.sh`, `nvidia-driver --from`); `floppaunpack` leaves them out on other
  PCs. Cards put in later: `floppaos-nvidia.service` with internet. Secure Boot: Arch's kernel loads unsigned modules (no
  MODULE_SIG_FORCE, no automatic lockdown), so the driver should work with it; not tried. The graphics page, Game Mode (NVML), the PC check and
  the Windows app know NVIDIA. Tested in `iso.yml` with a pretend RTX 4060 and the real packages. **No real NVIDIA card seen yet.**
  To release: branch `release-0.6.0` has README, website, guide, llms.txt and release notes ready; it needs the public image's
  checksum. Before that: one real card (PC check report, a game, sleep and wake up). Later: VRR / HDR, the graphics page's DLSS, cards before GTX 16.
- Floppa Files (0.5.10): `packages/floppaos-files`, source and website in the repo `floppa-files`, folder `app` (its README says how to release). Default for folders: `packages/floppaos-notepad/mimeapps.list`; taskbar and Win+E for existing users: `floppaos-user-defaults`, `files-1`.
