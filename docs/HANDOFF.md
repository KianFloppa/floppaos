# Handoff, 24 December 2026, evening

Open work, in this order. Remove a point when it is done.

1. **Check Floppa Shot 1.2.2 in the installed system** (released, in FloppaOS 0.4.2): its clipboard and popup were tested in
   sway, not yet in KWin with the whole app. `install-test.yml`, `only=MEASURE` presses Print and takes pictures; it installs the
   newest test image, so build one first (`iso.yml`, release empty).
3. **Windows app 0.1.11** (Dual Boot, with the 0.4.0 image, which is public): `dualboot-app.yml` with publish=true, then version,
   checksum and address in `site/dualboot.json`, `python3 tools/site.py`, push.
4. **AMD graphics: list of games** with the FSR they come with and whether the newest one is used, and for native Linux games a
   button "Use the Windows version" (Steam's own choice per game; native games' built-in FSR cannot be exchanged).
5. **FINALS DATA, lobby ranks slow on Linux**: the board itself loads in under a second; next suspect is tesseract
   (`src/scan.rs`, `read_screen`), one start per reading. Measure first. The site already has the newest game update (12.8.0).
