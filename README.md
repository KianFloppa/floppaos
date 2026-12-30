# Floppa Terminal

**Moved:** this app now lives in [KianFloppa/floppa-terminal](https://github.com/KianFloppa/floppa-terminal), with its website and releases. This branch is only kept as it was; nothing reads it any more.

A fast terminal for Linux and Windows, written in Rust. Tabs, screens side by side, search, links, 24-bit color.

- **Tabs and splits:** Ctrl+Shift+T new tab, Ctrl+Shift+D split right, Ctrl+Shift+E split down, Ctrl+Shift+arrows change the screen, Alt+1 to 9 choose a tab
- **Copy like on Windows:** Ctrl+C copies marked text and stops the program when nothing is marked, Ctrl+V pastes (can be switched off)
- **Find:** Ctrl+Shift+F, also with regular expressions
- **Links:** Ctrl+click opens them
- **Asks** before it closes while a program is running
- **Starts like Konsole and xterm:** `-e command`, `--hold`, `--workdir folder`

Pasted text can't press keys: control codes are taken out.

Website and downloads: [floppaterminal.pages.dev](https://floppaterminal.pages.dev/). This branch of the FloppaOS repo holds only this app.

## Building

Release: raise `version` in Cargo.toml, write one line into `RELEASE` and push. GitHub tests, builds and publishes it.

`cargo build --release`, tests with `cargo test`.

## License

MIT, see [LICENSE](LICENSE). The terminal core is [alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0), the window [egui](https://github.com/emilk/egui) (MIT or Apache-2.0).
