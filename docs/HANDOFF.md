# Handoff, 25 December 2026

Everything planned is released (FloppaOS 0.5.10, public image 0.4.0, Dual Boot 0.1.11, Floppa Shot 1.2.2, FINALS DATA 1.6.0).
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

- Floppa Files (0.5.10): `packages/floppaos-files`, source and website in the repo `floppa-files`, folder `app` (its README says how to release). Default for folders: `packages/floppaos-notepad/mimeapps.list`; taskbar and Win+E for existing users: `floppaos-user-defaults`, `files-1`.
- NVIDIA, first step (0.5.9): `packages/floppaos-setup/nvidia-driver`, `floppaos-nvidia.service`, `floppaos-nvidia.conf`, and `modprobe.blacklist` in `iso/build.sh`.
  Tested: the image starts to the desktop in a virtual PC with its graphics driver kept out; the driver step with Arch's real packages
  and a made-up RTX 4060 (the driver fits the kernel). **No real NVIDIA card seen yet.** The public image 0.4.0 does NOT have it (a card may stay
  black there): the README and the website keep saying "AMD only" until a public image with it is out. Next: the first real card's
  PC check report, then VRR / HDR, the Game Mode page and the AMD page on NVIDIA, cards before GTX 16.
