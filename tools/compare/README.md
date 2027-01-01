# FloppaOS compared with a normal Arch Linux with KDE Plasma

Both systems are really installed, in the same virtual PC in the cloud, and measured by turns with the same script. It shows how much a
system needs before you do anything with it. It says **nothing about FPS in games**: the virtual PC has no graphics card.

## What is compared

| | Arch with KDE | FloppaOS |
| --- | --- | --- |
| Installed with | Arch's live stick of this month and its own guided installer, `archinstall` | the newest private FloppaOS image and its own installer (`dualboot/test/install-test.sh`, `ONLY=1`) |
| Brought up to date with | `pacman -Syu` | what the button "Update FloppaOS" runs (`update-system`, pacman inside) |
| Drive | ext4, 30 GB | ext4, 30 GB |
| Boot menu | systemd-boot, as the installer sets it | GRUB, as the installer sets it when FloppaOS is alone on the PC |

Both get their packages from Arch's servers in the same job, minutes apart. The table lists every package that both have in another version.

### What "a normal Arch" is

`arch.json` holds the answers to the guided installer. Every question that has a default keeps it: kernel `linux`, systemd-boot with one kernel
file (UKI), compressed memory (zram), time over the internet, graphics drivers "All open-source", login screen Plasma Login Manager, and for KDE Plasma the
recommended choice, the package `plasma-meta`. Chosen by us: ext4 (the installer asks), Network Manager and PipeWire (FloppaOS has both), the
server `geo.mirror.pkgbuild.com`, and the packages `dolphin` and `konsole`, because the installer's Plasma comes without a file manager and a terminal.
Not added: a browser, Steam, Bluetooth and printing (the installer leaves them off). That makes this Arch smaller than most people's.

Sources, archinstall 4.5 (package of 2026-09-29, the newest on 2027-01-01):
[Plasma](https://github.com/archlinux/archinstall/blob/4.5/archinstall/default_profiles/desktops/plasma.py),
[every desktop](https://github.com/archlinux/archinstall/blob/4.5/archinstall/default_profiles/desktop.py) (nano, vim, openssh, htop, wget, smartmontools, xdg-utils),
[defaults of the menu](https://github.com/archlinux/archinstall/blob/4.5/archinstall/lib/global_menu.py),
[sound](https://github.com/archlinux/archinstall/blob/4.5/archinstall/applications/audio.py),
[network](https://github.com/archlinux/archinstall/blob/4.5/archinstall/lib/network/network_handler.py),
[plasma-meta](https://archlinux.org/packages/extra/any/plasma-meta/). The job installs with the version on the stick and prints it.

## The virtual PC

QEMU with KVM on a GitHub runner: 4 processors, 8 GB memory, NVMe drive, UEFI, 1280x800 without scaling, network, no graphics card (the processor draws
the picture). GitHub's runners are not all alike, so both systems are measured in one job on one runner, by turns: Arch, FloppaOS, Arch, FloppaOS ...

## Order of a run

1. Install both, put the same small helper in both (`agent.sh`, 2 MB, not counted).
2. Start, log in, update. Start again, log in, wait: this login does not count, both systems do things once.
3. 5 starts of each, by turns. Before each start the runner forgets what it has read of the drives.

## What is measured, and how

Times come from outside, by looking at the screen of the virtual PC 5 times a second (20 times for programs), so no system can say it is ready before it is.

- **Login screen**: from power on until everything that one can see on it is there for the first time. Compared is with the picture it then stays with.
  Only points with detail count (edges, icons, text), 90 % of them have to be there. On FloppaOS's black desktop an empty black screen is otherwise
  "99 % finished"; the first try of this comparison had that mistake and gave FloppaOS a login of 1.3 seconds.
- **Desktop**: from Enter after the password until the same is true for the desktop, and on its own for the taskbar.
  The pictures that counted as finished, and the ones before them, are in the artifact (`*-proof-*`, `*-finished`).
- **Calm**: from Enter until the virtual PC needs less than a quarter of one processor for 3 seconds.
- **Memory**: `/proc/meminfo`, 30 seconds after login and after 3 minutes of rest (210 seconds after login). "Used" is total - free - buffers - caches + shared, like
  `free`. Then once more after emptying all caches. Per program as PSS: memory that several programs share is split between them.
- **Rest**: one minute in which nobody touches anything. Processor time from `/proc/stat` and, from outside, that of the whole virtual PC;
  wake-ups are the interrupts in `/proc/stat` (a virtual processor does not count how often it leaves its sleep).
- **Programs**: from the order to open until 90 % of the detail that comes onto the screen is there. "First time" with emptied caches, "again" right after closing it.
  Memory is the PSS of every process that came with it.
- **Drive**: all files of the system and of the EFI partition (on Arch the kernel lies there), without pacman's downloads, which are shown on their own.

The table shows the middle value (median) and the lowest and highest. "Better" and "worse" only where the two are more than 3 % apart and not a single start
of one reaches the other; everything else is "about equal".

## Repeat it

On GitHub: Actions, `compare`, Run workflow (`starts`: how many). It takes about two hours. Everything happens twice, on two runners
that know nothing of each other, to see whether the results repeat. The table with both is in the summary and the log of the job `table`;
`result.json` and the pictures are in the artifacts `compare-1` and `compare-2`.

On a PC with Linux, KVM, QEMU, OVMF and a FloppaOS image, as root, the steps of `.github/workflows/compare.yml`:

```
tools/compare/arch.sh archlinux.iso /mnt/compare/arch
ONLY=1 dualboot/test/install-test.sh floppaos.iso payload /mnt/compare/floppaos
tools/compare/prepare.sh /mnt/compare/arch/disk.raw 2
tools/compare/prepare.sh /mnt/compare/floppaos/disk.raw 5 1
tools/compare/compare.py run /mnt/compare 5
tools/compare/compare.py table /mnt/compare/result.json
```

`compare.py table` also takes several results and puts them next to each other.

## What limits it

- A virtual PC without a graphics card. Effects are drawn by the processor, real drivers don't load, and a real PC starts faster or slower.
- No games, no FPS, no battery.
- FloppaOS keeps the helpers for virtual PCs (VMware, VirtualBox, QEMU) here; on a real PC it removes them.
- On drives with more than 38 GB free, FloppaOS makes an 8 GB file as spare memory. The drive here is too small for that, so it is missing in the numbers.
- The Arch here has no browser and no Steam, FloppaOS has both. Whoever adds them to Arch gets closer to FloppaOS's size.
- The programs compared are different ones (Dolphin and Floppa Files, Konsole and Floppa Terminal) that can do different things.
