# Changes

## 0.2.0 (2027-01-01)
The first release for every Linux. Before, Floppa Fetch came with FloppaOS only.

- Your own picture: `floppafetch --picture FILE.png`. It is remembered. `--picture caracal` goes back.
- `--width` and `--letters` change how your own picture looks.
- `--help` and `--version`. An unknown option gets a message.
- In a terminal too narrow for the picture and the list, only the list is shown, and no line breaks.
- More systems: packages are counted on Fedora, openSUSE, Alpine and Gentoo too. Names of many more desktops, window managers and terminals.
- Laptops show their battery. ARM boards show their name and processor.
- PCs with more than one processor, and virtual PCs, show the right number of cores.
- Names that come from outside (PC, screen, terminal) can no longer bring control characters into the terminal.
- Faster: package lists are read only once, and on Wayland the window manager is found without looking through all programs.

## 0.1.0
The version in FloppaOS 0.7.12.
