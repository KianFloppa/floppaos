# Floppa Calculator

**Moved:** this app now lives in [KianFloppa/floppa-calculator](https://github.com/KianFloppa/floppa-calculator), with its website and releases. This branch is only kept as it was; nothing reads it any more.

A fast, exact calculator for Linux and Windows, written in Rust.

- **Exact:** 1/3 × 3 is 1. It calculates with fractions of any size and only rounds roots, sines and the like
- **Standard:** type the whole line, the result appears while you type
- **Scientific:** trigonometry in degrees, radians and gradians, logarithms, roots, factorials, combinations, averages, deviation, constants
- **Programmer:** hexadecimal, decimal, octal and binary at once, 8 to 64 bits, every bit can be clicked
- **History:** click a result to use it again
- **In a terminal:** `floppa-calculator "2+3*4"`

Website and downloads: [floppacalculator.pages.dev](https://floppacalculator.pages.dev/). This branch of the FloppaOS repo holds only this app.

## Building

Release: raise `version` in Cargo.toml, write one line into `RELEASE` and push. GitHub tests, builds and publishes it.

`cargo build --release`, tests with `cargo test`.

## License

MIT, see [LICENSE](LICENSE). The window is [egui](https://github.com/emilk/egui) (MIT or Apache-2.0), large numbers come from [num](https://github.com/rust-num/num) (MIT or Apache-2.0).
