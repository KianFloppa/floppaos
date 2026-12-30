# Claude instructions for Floppa Beats

Kian's own music program (Rust, Linux and Windows from the same code), started 2026-12-30. Read README.md first.

- Public, MIT. It lives on the branch `floppa-beats` of the public repo floppaos (own history, never merge it into `main`) until it has
  a repo of its own; then change REPO and CODE in `tools/build_site.py`, the Cloudflare Pages project `floppabeats` and this line.
- Release: raise `version` in Cargo.toml, one plain line into `RELEASE`, push. The workflow does the rest. FloppaOS takes it as the
  optional app `floppaos-beats` (packages/floppaos-beats on `main`).
- The website is `tools/build_site.py`; its pages are never edited by hand. No scripts, nothing from other addresses.
- Never use the name, look, sounds or files of FL Studio (Image-Line's trademark). All sounds are calculated or the user's own.
- The sound thread (`audio.rs`, `engine.rs`, `voice.rs`, `fx.rs`) never waits, never reads files and never frees a song.
- Preview and export use the same code. After every change there: `cargo test --release`.
- The tests in `app.rs` click in the real window: add one for every new thing that is done with the mouse.
- No emoji or symbol glyphs in UI texts. Nothing updates or downloads by itself without asking once.
- Never build on Kian's PC.
- `FloppaBeats picture out.ppm rack|piano|mixer 1400 860` shows the window without a screen (Linux).
