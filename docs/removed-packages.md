# What FloppaOS leaves out

FloppaOS is built from Arch Linux's live image, which is also a rescue stick for technicians. Since 0.1.3-preview the parts a
gaming desktop does not need are left out: **96 packages (299 MB)** and about 27,000 documentation files (200 MB).

Everything here can be installed again: `sudo pacman -S <package>`. The list is made in `iso/build.sh` (`DROP`).

| Group | Size | What it was for | What you notice |
|---|---|---|---|
| **Disk rescue and rare file systems**: `testdisk`, `ddrescue`, `partimage`, `partclone`, `fsarchiver`, `gpart`, `bcachefs-tools`, `jfsutils`, `nilfs-utils`, `sdparm`, `sg3_utils`, `udftools` | 20 MB | Repairing or cloning broken disks from a USB stick. | Nothing. ext4, btrfs, xfs, NTFS, FAT and exFAT still work. JFS, NILFS2 and bcachefs disks cannot be formatted or repaired without them. |
| **Network analysis and server tools**: `nmap`, `tcpdump`, `bind`, `ldns`, `ndisc6`, `darkhttpd`, `nfs-utils`, `open-iscsi` | 40 MB | Examining networks, small servers, network disks for servers. | Nothing on a home PC. NFS shares (some NAS boxes) need `nfs-utils`; Windows shares (SMB) still work. The commands `dig` and `nmap` are gone. |
| **VPN and dial-up programs for the terminal**: `openvpn`, `openconnect`, `vpnc`, `pptpclient`, `xl2tpd`, `wvdial` | 7 MB | Old or company VPNs, modems. | WireGuard still works in the network settings. An OpenVPN or company VPN needs its package (it also needed an extra one before). |
| **Terminal programs**: `vim`, `irssi`, `lynx`, `lftp`, `mc`, `screen`, `tmux` | 24 MB | Text editor, chat, web browser, FTP, file manager, all without windows. | Floppad (editor), Floppa Browser and Floppa Files (files) do these jobs. `nano` stays for the terminal. |
| **Security tools for experts**: `sequoia-sq`, `openpgp-card-tools`, `tpm2-tools` | 30 MB | Encryption keys and chips on the command line. | Nothing. Updates and Secure Boot do not use them. |
| **NVIDIA firmware**: `linux-firmware-nvidia`, `linux-firmware` | 104 MB | Firmware for NVIDIA graphics cards (`linux-firmware` itself is only a list of the other firmware packages, which all stay). | Nothing on AMD. FloppaOS does not support NVIDIA yet; the firmware comes back with that support. |
| **Marvell firmware** (since 0.1.4-preview): `linux-firmware-marvell` | 79 MB | Wi-Fi chips of some older laptops and tablets, server network cards. | Nothing on most PCs. No Wi-Fi on a PC with a Marvell chip: connect it by cable or phone (USB) and run `sudo pacman -S linux-firmware-marvell`. |
| **A second web browser engine** (since 0.1.4-preview): `qt6-webengine`, `signon-ui`, `qt6-webchannel`, `openh264`, `re2`, `minizip` | 287 MB | The sign-in window of KDE's "Online Accounts" settings page. | You cannot add online accounts (Google and others) in System Settings; that page is hidden. Firefox and everything else work as before. To get it back: `sudo pacman -S signon-ui`, then delete the two lines about it from `~/.config/kdeglobals`. |
| **Helper packages** only the programs above used | 54 MB | `ccid`, `ding-libs`, `dnssec-anchors`, `flex`, `gssproxy`, `jemalloc`, `libmaxminddb`, `libotr`, `libuv`, `m4`, `nfsidmap`, `oath-toolkit`, `open-isns`, `pkcs11-helper`, `rpcbind`, `stoken`, `vim-runtime`, `wvstreams` | Nothing. |
| **VLC parts** | 19 MB | `a52dec`, `faad2`, `freeglut`, `jasper`, `libebml`, `libmatroska`, `libmng`, `libshout`, `libvlc`, `lua54`, `phonon-qt6`, `phonon-qt6-vlc`, `python-six`, `twolame`, `vlc-plugin-a52dec`, `vlc-plugin-alsa`, `vlc-plugin-archive`, `vlc-plugin-dav1d`, `vlc-plugin-dbus`, `vlc-plugin-dbus-screensaver`, `vlc-plugin-faad2`, `vlc-plugin-flac`, `vlc-plugin-gnutls`, `vlc-plugin-inflate`, `vlc-plugin-journal`, `vlc-plugin-jpeg`, `vlc-plugin-matroska`, `vlc-plugin-mpg123`, `vlc-plugin-ogg`, `vlc-plugin-opus`, `vlc-plugin-png`, `vlc-plugin-shout`, `vlc-plugin-speex`, `vlc-plugin-tag`, `vlc-plugin-theora`, `vlc-plugin-twolame`, `vlc-plugin-vorbis`, `vlc-plugin-vpx`, `vlc-plugin-xml`, `vlc-plugins-base` | Not removed by FloppaOS: Arch's packages stopped needing them. Haruna (the video player) does not use VLC. |

Since 0.1.6-preview also: **Okular** (20 MB, PDF viewer; Floppa Browser does that, but not EPUB books) and, now optional in
"Apps" and in the installer, **Floppa Studio** (396 MB), **Floppa StreamChat** (20 MB) and **FINALS DATA** (7 MB).

Since 0.4.0 also:

| Package | Size | What you notice |
|---|---|---|
| **Spectacle** (`spectacle` and its helpers) | 41 MB | Nothing: Floppa Shot takes the screenshots and reads the screen itself. |
| **MangoHud** (`mangohud`, `lib32-mangohud`, with matplotlib and numpy) | 166 MB | The FPS overlay is now one click in "Apps". PCs that already use it keep it. |
| **Git** (`git`) | 35 MB | Only new installations: programmers and AUR users install it with `sudo pacman -S git`. |
| **Virtual PC helpers** (`open-vm-tools`, `virtualbox-guest-utils-nox`, `hyperv`, `qemu-guest-agent`), since 0.5.1 | small | Nothing on a real PC. They only work when FloppaOS itself runs inside VMware, VirtualBox, Hyper-V or QEMU; there they stay. |

Since 0.7.9 also, what was left of Arch's rescue stick on installed PCs (`packages/floppaos-setup/live-leftovers`): at the
installation, and once on PCs that have FloppaOS already. None of it runs in the background.

| Package | Size | What you notice |
|---|---|---|
| **zsh** with its settings (`zsh`, `grml-zsh-config`) | 7 MB | Nothing: the terminal uses bash. It stays when an account uses it, has settings or a history for it, or a script needs it. |
| **Manuals about the system for programmers** (`man-pages`) | 2 MB | `man 7 signal` and the like are gone. The manuals of the commands stayed until 0.7.12. |
| **reflector** | under 1 MB | Nothing: "Update FloppaOS" chooses the download servers itself. It stays when it is switched on. |
| **Installing Arch by hand** (`arch-install-scripts`) and **drives over the network** (`nbd`, `mkinitcpio-nfs-utils`) | under 1 MB | Nothing. `arch-chroot`, for repairing an installed system, stays on the USB stick. |
| **Virtual PC helpers** (see above) | 13 MB | New installations on a real PC no longer get them at all; until now they went with the first update. |

What somebody installed again, or another package needs, stays. `mkinitcpio-nfs-utils` only goes at new installations.

Since 0.7.12 also programs for the terminal that nothing in FloppaOS uses, in the same way (once, and not where there is a sign that somebody uses them):

| Package | Size | What you notice |
|---|---|---|
| **The command `man`** (`man-db` with `groff`) | 12 MB | `man pacman` is gone; `pacman --help` and the manuals at man.archlinux.org are there. Its daily job is gone too. `less` stays. Back: `sudo pacman -S man-db`. |
| **Old USB sticks for mobile internet** (`usb_modeswitch` with `tcl`) | 14 MB | Only with such a stick. It stays when mobile internet is set up. |
| **Drives:** `nvme-cli`, `hdparm`, `gptfdisk`, `fatresize`, `mmc-utils`, `lsscsi`, `dmraid` | 10 MB | Nothing: Floppa Files, Drives and the installer do not use them. `hdparm` with settings and `dmraid` in use stay. |
| **Network:** `dhcpcd`, `wireless_tools`, `b43-fwcutter` | under 1 MB | Nothing: NetworkManager and `iw` do that. |
| **Others:** `terminus-font`, `pv`, the settings for the terminals foot, Ghostty, kitty, kmscon and rxvt | 3 MB | Nothing in Floppa Terminal. Who installs one of these terminals gets its settings with it. |

KDE's search bar (KRunner) belongs to Plasma and stays installed, but since 0.7.12 no key opens it: Win+R, Alt+Space, Alt+F2 and the search key open the
start menu, which finds apps, settings, files, sums and commands. So it is never started and takes no memory.

Start menu entries of test programs that only came along as parts of others (Qt Designer, Qt Assistant, Qt Linguist, D-Bus
Viewer, vkcube, lstopo, qv4l2, qvidcap, mpv) are hidden; the programs stay (`packages/floppaos-look/left-out`).

Less work in the background: KDE's index of all file names is off since 0.7.9. The start menu and Floppa Files find files without it, only
KDE's own bar does not (System Settings, File Search switches it on; the program itself belongs to Plasma and stays); Solaar is gone since 0.7.7: DPI and polling rate of Logitech mice are our own program. Konsole and KCalc are gone since 0.7.7,
Floppa Terminal and Floppa Calculator are in their place.

## Documentation files

`/usr/share/doc`, `/usr/share/gtk-doc` and the manual sections 2, 3 and 3p (for programmers) are not unpacked, now and in
later updates (`NoExtract` in `/etc/pacman.conf`). Manuals of commands (for who installs `man-db`) and all licences stay. KDE programs'
offline handbooks are part of this; their Help menu can still open the online handbook. To get them back, delete the
`NoExtract` line and reinstall the package.

## Looked at and kept

- PDF and camera picture previews in the file manager (`kdegraphics-thumbnailers` with Ghostscript, 55 MB).
- KDE's file search index (`baloo`, 15 MB, runs in the background). Off since 0.7.9 (above), Plasma needs the package.
- `iwd` (3 MB), a second program for Wi-Fi that does not run: it also keeps the name `wlan0`. Without it the Wi-Fi card gets another name, and
  saved connections that are tied to the old one would stop working.
- Firmware only for the parts of this PC (all of it is about 300 MB with the sound firmware; each PC needs a part): after a new Wi-Fi card or mainboard there would be no internet to get it with.
- Files for building programs (`/usr/include`, static libraries; up to 290 MB): programs from the AUR need them.

## What stays on purpose

- Screen reader and braille support (`brltty`, `espeakup`, `espeak-ng`, about 42 MB; none of it runs until it is switched on), all languages, all fonts.
- Firmware for AMD, Intel, Realtek, Atheros, MediaTek and Broadcom: without it Wi-Fi or Bluetooth fails on some PCs.
- Drivers for running in VirtualBox, VMware, Hyper-V and QEMU.
- All games, desktop and Secure Boot parts, and all 32-bit libraries.
