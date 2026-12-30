# Change-over and tests
- `packages/floppaos-desktop-switch`: before every start of the taskbar KDE's names in the layout become ours, or KDE's again when ours is missing, does not load or the taskbar crashed twice within three minutes. By hand: `/usr/lib/floppaos/desktop-switch back` (all, exactly as before), `back tray` (one), `on`, `facts`.
- All parts depend on it. KDE's parts and `floppaos-taskbar` stay installed: they are what comes back.
- `.github/workflows/desktoplab.yml` (branch `fd-all`): every part alone, all together in a real Plasma (`tools/desktoplab`), and as an update in the real live desktop of the newest private image with clicks and pictures (`dualboot/test/fd-test-run.sh`). `wm-test.yml`: the window manager.

**Measured, all parts together against KDE's** (three starts each by turns, plasmashell and our programs, GitHub's PC, 30 December): start 1243 ms of processor instead of 1487 ms, memory 348 MB instead of 355 MB, idle the same (10 to 20 ms in 30 s). So it is a little lighter; nobody should promise more.
