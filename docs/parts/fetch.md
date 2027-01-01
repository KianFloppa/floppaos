# Floppa Fetch (`packages/floppaos-fetch`)
`floppafetch` in the terminal: what is in this PC, next to the Floppa cat. Like neofetch and fastfetch, written new, without code of theirs.

- Rust, only the standard library, one file of 0.4 MB. It reads files (`/proc`, `/sys`, the package folder) and starts no other program.
- Shows system, kernel, screens by their names, desktop, window manager, processor, graphics card (AMD's own list tells apart cards with one number), driver (and whether it is the faster build), memory, drive, Proton, Game Mode. Not the address in the network: people post pictures of this.
- `--plain` is only the list (also in a pipe and with `NO_COLOR`), `--color` keeps the picture in a pipe. `FLOPPAFETCH_ROOT` reads another system, for tests.
- The window manager is KWin and is called that: FloppaOS does not have one of its own (docs/parts/wm.md).
- The cat is a drawing of our own (`core/art/caracal.svg`, `draw.py`); `make.py 58` turns it into the letters in `core/src/cat.bin`.
- It works on other Linux systems too; parts that only FloppaOS has are left out there.
