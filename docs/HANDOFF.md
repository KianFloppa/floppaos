# Handoff, 24 December 2026, evening

Open work, in this order. Remove a point when it is done.

1. **Check Floppa Shot 1.2.2 in the installed system** (released, in FloppaOS 0.4.2): its clipboard and popup were tested in
   sway, not yet in KWin with the whole app. `install-test.yml`, `only=MEASURE` presses Print and takes pictures; it installs the
   newest test image, so build one first (`iso.yml`, release empty).
2. **`release.yml` / public image**, see 3.
3. **Public image 0.4.0**: the ISO is on floppaos.pages.dev/download/ (SHA-256
   72f1eb24a5dfb3da1a6e13ae7aa9e19148ca995f1ca7d09b09cc24387ff82200, 2181398528 bytes), the GitHub release is still a draft. Notes:
   `docs/releases/0.4.0.md`; still to write there: the packages in the FAILED.txt of `sources-0.4.0` (libnftnl, nftables: in
   sources-0.3.0; kwin 6.8.4-3: in sources-0.1.3-preview; gdbm, libcanberra, libnewt as in the 0.1.4 notes; floppa-ntfsresize: our
   own recipe in `packages/`). `release.yml` wants VERSION to be the same version, so run it from a branch with VERSION 0.4.0, or
   build a new image of the newest version. After that `site/iso.json` and the Dual Boot app 0.1.11 (`download.rs`: version,
   SHA256, SIZE, URL; Cargo.toml and Cargo.lock).
4. **AMD graphics: list of games** with the FSR they come with and whether the newest one is used, and for native Linux games a
   button "Use the Windows version" (Steam's own choice per game; native games' built-in FSR cannot be exchanged).
5. **FINALS DATA, lobby ranks slow on Linux**: the board itself loads in under a second; next suspect is tesseract
   (`src/scan.rs`, `read_screen`), one start per reading. Measure first. The site already has the newest game update (12.8.0).
