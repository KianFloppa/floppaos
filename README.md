![Floppa Fetch in a terminal: a caracal made of letters, next to it a list of what is in the PC](docs/floppafetch.png)

# Floppa Fetch

Shows what is in your PC in the terminal, next to a caracal or your own picture. For every 64-bit Linux.

## Install

Download the file for your processor, unpack it and put it where your system finds programs:

```sh
curl -LO https://github.com/KianFloppa/floppa-fetch/releases/latest/download/floppafetch-x86_64.tar.gz
tar xzf floppafetch-x86_64.tar.gz
sudo install floppafetch-x86_64/floppafetch /usr/local/bin/
```

For ARM processors, such as the Raspberry Pi with a 64-bit system, write `aarch64` instead of `x86_64`. It is one file and needs no other packages.
`SHA256SUMS` on the [release page](https://github.com/KianFloppa/floppa-fetch/releases) has the checksums. In [FloppaOS](https://github.com/KianFloppa/floppaos) it is already there.

To remove it: `sudo rm /usr/local/bin/floppafetch` and `rm -r ~/.config/floppafetch`.

With Rust (1.88 or newer) you can build it yourself: `cargo install --git https://github.com/KianFloppa/floppa-fetch`

## Your own picture

```sh
floppafetch --picture my-picture.png
```

![The same list next to a hot-air balloon made of coloured blocks](docs/own-picture.png)

From then on `floppafetch` shows your picture. See-through parts stay see-through. Try it with [example/balloon.png](example/balloon.png).

- `floppafetch --width 30` makes it smaller or bigger (4 to 200 columns, normally up to 44).
- `floppafetch --letters` draws it with letters, `--blocks` with blocks again.
- `floppafetch --picture caracal` brings the caracal back.

It reads PNG files, up to 16384 pixels a side, but not interlaced ones. To make a PNG from a JPEG, save it as PNG in any picture program, or use ImageMagick: `magick photo.jpg photo.png`

The picture is converted once and kept in `~/.config/floppafetch/picture`. `--width` and `--letters` read the PNG again, so it has to be where it was.

## Options

| | |
|---|---|
| `--picture FILE.png` | use your own picture from now on |
| `--picture caracal` | back to the caracal |
| `--width N` | your own picture N columns wide |
| `--letters`, `--blocks` | your own picture made of letters, or of blocks |
| `--plain` | only the list, without colours |
| `--color` | keep picture and colours when the output goes to a file or another program |
| `--help`, `--version` | |

With `NO_COLOR` set, only the list is shown. Picture and list need some room: with the caracal about 110 columns. In a narrower terminal you get the list alone.

To see it in every new terminal, put `floppafetch` at the end of `~/.bashrc` or `~/.zshrc`.

## What it does not show

- **Your IP address.** People post pictures of this, and the address is nobody's business.
- **What it does not know.** It reads files (on Wayland it also asks the kernel which program draws the windows), starts no other programs and does not use the network. When something cannot be found out that way, the line is left out. Examples: the number of packages on NixOS, the version of the shell on Fedora, the memory of NVIDIA and Intel cards.
- **The refresh rate and the chosen resolution.** The size behind "Display" is the one the screen prefers.

## Speed

Measured on a virtual PC with two cores and Ubuntu 24.04 (1070 packages), half of 500 runs are faster than this:

| | time | memory |
|---|---|---|
| Floppa Fetch 0.2.0 | 2.4 ms | 1.9 MB |
| fastfetch 2.74.0, set to the same lines | 4.7 ms | 7.5 MB |

[fastfetch](https://github.com/fastfetch-cli/fastfetch) can show much more and has many more settings. This PC has no graphics card, so the line for it was off in fastfetch and is not part of the comparison.

## For developers

Rust, only the standard library. `src/facts.rs` finds out what is in the PC, `src/packages.rs` reads the lists of packages, `src/picture.rs` reads PNG files and draws them.
`cargo test` runs the tests, also on pretend systems (`tests/systems.rs`). `FLOPPAFETCH_ROOT=/some/folder` looks at another system in a folder.
`tools/pictures.sh` makes the pictures on this page: real output, but of made-up PCs. The caracal is drawn in `art/`.

Something wrong or missing on your system? Open an issue with the output of `floppafetch --plain` and say what it should be.

## License

[GPL-3.0-or-later](LICENSE)
