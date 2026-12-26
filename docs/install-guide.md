# Install guide

Two ways to get FloppaOS. The ISO has been tested in virtual machines so far
(see `CHANGELOG.md`).

> **FloppaOS supports AMD graphics cards (Radeon), and NVIDIA from GTX 16 and RTX 20 on. NVIDIA is new and not yet tested on a real card. Intel comes later.**
>
> **No warranty.** FloppaOS is a free hobby project. Installing it, or the Setup Pack, is at
> your own risk. Back up your files first, especially if you install FloppaOS next to Windows.

| | Way 1: Setup Pack | Way 2: FloppaOS ISO |
|---|---|---|
| You install | CachyOS (KDE Plasma), then run one command | FloppaOS itself, from its own installer |
| Updates | CachyOS updates as usual | Arch Linux updates, FloppaOS packages later |
| Good for | Trying the look on an existing CachyOS | Testing the real FloppaOS |

## Way 1: Setup Pack on CachyOS

1. **Install CachyOS with KDE Plasma** (from cachyos.org), on a PC or in a virtual machine such as
   VirtualBox. In the CachyOS installer pick **KDE Plasma**.
2. **Get FloppaOS.** In CachyOS open **Konsole** and type:
   ```sh
   git clone https://github.com/KianFloppa/floppaos.git
   cd floppaos
   ./install.sh
   ```
   Floppa Setup uses **kdialog**, a small KDE program, for its windows. CachyOS with KDE has it; if it is
   missing (for example on the CachyOS live system), `install.sh` asks: press **Enter** and type your
   password. This updates CachyOS and adds kdialog (a few minutes).
3. **What happens:** the FloppaOS look is applied (black taskbar, FloppaOS Start menu, icons, shortcuts) and
   **Floppa Setup** opens. Tick what you want and press the button: it installs the Floppa Launcher and pins
   it to the taskbar. The launcher then installs the games.
4. **Log out and back in once**, so all Windows shortcuts work.
5. **Optional:** a black login screen too (asks for your password): `sudo ./look/login-screen.sh`.

Update later: `cd floppaos && git pull && ./install.sh`. Undo: `./uninstall.sh` (back to KDE's own look).

## Way 2: FloppaOS ISO (virtual machine or USB stick)

1. **Get the ISO** from [floppaos.pages.dev](https://floppaos.pages.dev/#download) and check it: the
   SHA-256 checksum next to the download must match. On Windows, in PowerShell:
   `Get-FileHash floppaos-0.6.11-x86_64.iso`; on Linux: `sha256sum floppaos-0.6.11-x86_64.iso`.
2. **Start it** in a new virtual machine, for example in VirtualBox: type Arch Linux (64-bit), **UEFI on**,
   6 GB memory, 4 cores, a new 20 GB disk, 3D acceleration on, the ISO in the optical drive. On a real PC:
   write the ISO to a USB stick of 4 GB or more (everything on it is deleted), for example with Rufus in
   **DD Image mode**, switch **Secure Boot off** in the PC's settings first (the USB stick does not start with it
   on), and start the PC from the stick.
3. **Install.** On the live desktop double-click **Install FloppaOS** (also pinned on the taskbar). Pick
   language, time zone and keyboard, then **Erase disk** (only the VM's own empty disk), then your name and
   password. On **Floppa games** tick what Floppa Setup should do after the first start (Floppa Launcher and
   taskbar pin are ticked; Wine is not). On **Secure Boot** tick the box if your PC needs Secure Boot (some Windows
   games with anti-cheat do), and write the 8-digit code down. Wait until it says it is done, close the installer
   and shut down.
4. **First start.** Remove the ISO from the VM (VirtualBox: Settings → Storage → remove the disk image),
   start the VM, log in. Floppa Setup does what you ticked (it needs internet; offline it tries again at the
   next login) and shows what it did. There is no boot menu when FloppaOS is the only
   system; press **Esc** right after the maker's logo to see it (for example for the "Advanced options").
5. **Secure Boot** (only if you ticked it): at the first start a blue screen appears. Press a key within 10
   seconds, choose **Enroll MOK**, **Continue**, **Yes**, type the code at "Password:", choose **Reboot**. Then
   switch Secure Boot back on in the PC's settings. Missed it? After login FloppaOS offers a new code.

## Way 3: next to Windows, without a USB stick

**FloppaOS Dual Boot** ([dualboot/README.md](../dualboot/README.md)) is a Windows app that does the preparation: it
downloads FloppaOS, makes room on the drive and starts the installer at the next restart. New, not yet used on a real PC.

1. Back up your important files. Open FloppaOS Dual Boot ([download](https://floppaos.pages.dev/#download)) and allow admin rights.
2. Pick the drive and how much space FloppaOS gets, then **Prepare FloppaOS**.
   "Windows can only make it 2 GB smaller" although the drive has space? Windows cannot move some files, mostly the page
   file. The app names the file; for the page file and the hibernation file,
   **Fix this for me** turns them off, restarts the PC, and turns them on again when FloppaOS is prepared. For the Windows change journal (`$UsnJrnl`) the same button deletes
   it: no restart, none of your files are in it, and Windows makes a new one. For restore points it asks first, because
   System Restore cannot go back to them afterwards.
3. Secure Boot on? Use **Restart into PC settings**, switch it off, start Windows and open the app again.
4. **Restart and install.** Choose language, keyboard, name and password. There is no disk page.
5. Later, in Windows, open the app again: **Delete installer files** gives 3.5 GB back, **Remove FloppaOS** undoes it all.

## If something goes wrong

- **Do not start games in the VirtualBox VM.** Starting a game crashed VirtualBox itself (2026-11-21); a VM
  cannot use the real graphics card anyway. Games are tested on real hardware later.
- The desktop is slow in the VM: give the VM more cores and memory, and keep 3D acceleration on.
- Report problems as a GitHub issue in this repository, with a photo or screenshot.
