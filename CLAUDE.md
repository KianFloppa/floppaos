# Claude instructions for Floppa Beats

Kian's own music program (Rust, Linux and Windows from the same code), started 2026-12-30. Read README.md first.

- It lives on the branch `floppa-beats` of the private repo floppa-cut until it has a repo of its own. Never merge it into `main` there.
- Never use the name, look, sounds or files of FL Studio (Image-Line's trademark). All sounds are calculated or the user's own.
- The sound thread (`audio.rs`, `engine.rs`, `voice.rs`, `fx.rs`) never waits, never reads files and never frees a song.
- Preview and export use the same code. After every change there: `cargo test --release`.
- The tests in `app.rs` click in the real window: add one for every new thing that is done with the mouse.
- No emoji or symbol glyphs in UI texts. Nothing updates or downloads by itself without asking once.
- Never build on Kian's PC. Minutes are limited: change `BUILD` only when programs are needed.
- `FloppaBeats picture out.ppm rack|piano|mixer 1400 860` shows the window without a screen (Linux).
