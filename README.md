# Floppa Beats

Make music: patterns with steps, a piano roll, a playlist, a mixer with effects, own drums and an own synthesizer.
One program, written in Rust, for Linux and Windows. No account, no internet. **Status: first public version.**

Website and downloads: [floppabeats.pages.dev](https://floppabeats.pages.dev/). Licence: MIT.
This branch of the FloppaOS repo holds only Floppa Beats.

## What works

| Part | What it does |
| --- | --- |
| Channel rack | 16 steps a bar, up to 32 bars. Left click sets, right click removes, dragging does a whole row. Mute, solo, side, volume. |
| Piano roll | Click sets a note, drag moves it, its right edge changes the length, right click removes. Ctrl + drag chooses several, Ctrl+B doubles, Alt turns the grid off. Loudness below. |
| Playlist | 24 tracks. Click puts the pattern there, drag moves it, right edge makes it longer, Shift + drag copies. |
| Mixer | Master and 24 tracks. Effects: equalizer, filter, drive, compressor, pump, echo, reverb. |
| Sounds | 8 drums and 6 synthesizer sounds, all calculated by the program. Own files: WAV, MP3, FLAC, OGG, AIFF, by folder or dropped into the window. |
| Keys | The computer's keyboard plays the chosen channel. Space plays, L switches pattern and song, F6 / F7 / F9 the views, Ctrl+Z / Ctrl+Y. |
| Export | WAV (24 bit, 48 kHz). MP3 and FLAC when FFmpeg is installed. |

## Not there yet

VST and CLAP plugins, recording (microphone and MIDI keyboards), automation (a knob that moves over time), cutting and stretching of
sound files, sound files placed straight on the playlist by mouse, automatic saving into the file (after a crash the unsaved song does come back).

## Without a window

    FloppaBeats example song.fbeat          a small song to begin with
    FloppaBeats check song.fbeat            what is in it
    FloppaBeats export song.fbeat out.wav   writes the song

Songs (`.fbeat`) are plain JSON, see `src/song.rs`. 96 ticks are one beat.

## Building

GitHub builds and releases it: raise `version` in Cargo.toml, write one line into `RELEASE` and push. By hand: `cargo build --release`
(Linux needs `libasound2-dev`). Tests: `cargo test --release`.

| File | Part |
| --- | --- |
| `src/song.rs` | the song and its file |
| `src/voice.rs` | drums, synthesizer, sound files |
| `src/fx.rs` | effects |
| `src/engine.rs` | everything together, exact to the sample; the same code plays and exports |
| `src/audio.rs` | the sound card |
| `src/files.rs` | reading and writing sound files |
| `src/app.rs` | the window |
| `src/keep.rs` | the copy for after a crash |
| `src/update.rs` | new versions, only after a yes |
| `site/`, `tools/build_site.py` | the website |
| `window/` | draws the window with the processor (shared with Floppa Cut) |
