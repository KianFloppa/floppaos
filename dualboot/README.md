# FloppaOS Dual Boot

A Windows app that installs FloppaOS next to Windows **without a USB stick**. It can also remove FloppaOS again.

## What it does

1. **Checks the PC:** UEFI, memory, power, free space, Secure Boot, BitLocker, graphics card. USB drives are never offered.
2. **Downloads** the released FloppaOS image and checks its SHA-256. Nothing on the disk changes before that.
3. **Makes room:** first Windows checks the drive for errors (read only; with errors the app stops). The PC is kept
   awake while the app works. Then Windows shrinks its own drive (files stay). In the freed space, and only there, it makes
   `[Windows drive] [installer, 3.5 GB, FAT32] [FloppaOS]`. Is the page file or hibernation file in the way, one button turns
   both off and restarts; when FloppaOS is prepared, the app puts back exactly what was set before.
   Is the Windows change journal (`$UsnJrnl`) in the way, one button deletes it (no restart; Windows makes a new one).
   Restore points in the way: one button deletes them, after saying that System Restore cannot go back afterwards.
4. **Copies** the live system to the installer partition and reads it back to check it.
5. **Restarts once** into the installer. The start entry is used through UEFI's one-time `BootNext` and never put in
   the normal start order, so any later start is Windows again until FloppaOS is really installed.
6. **Afterwards** the app deletes the installer partition and gives its space back to Windows, or removes FloppaOS
   completely.

Progress is saved in `C:\ProgramData\FloppaOS Dual Boot\state.json` before and after each disk change, so a setup that
stopped halfway can be undone in the app.

## Why the installer cannot erase Windows

The normal installer has a disk page with "Erase disk". Here a second start-up image (`dualboot.img`, made by
`app/src/payload.rs` from `overlay/`) changes the running live system, not the released ISO:

- The disk page and disk step are gone from the installer's settings. The step `floppadualboot` takes their place.
- That step gets the partition's unique id and exact size on the kernel command line. It formats only that partition,
  and stops without writing if the id, size or type differ, if it is in use, or if it holds anything but ext4.
- The EFI partition is mounted, not formatted. `\EFI\BOOT\BOOTX64.EFI` stays as it is.
- `floppalocalclock` stores the clock as local time, so the time stays right in Windows.

## Limits

- **Secure Boot must be off** while installing (the live system is not signed). The installer's "Secure Boot" page sets
  it up for afterwards.
- **BitLocker** must be paused first. The app asks, and switches it on again when the installer files are deleted.
  Windows may then want the recovery key when it is started from the FloppaOS menu.
- Only GPT disks with an NTFS drive. At least 40 GB for FloppaOS, and 20 GB stay free for Windows.
- The .exe is not code-signed, so Windows SmartScreen warns about it.

## Files

| File | What |
|---|---|
| `app/src/steps.rs` | the plan, the steps, clean-up and removal |
| `app/src/disk.rs` | Windows' Storage commands (PowerShell) |
| `app/src/progress.rs` | the steps shown while FloppaOS is prepared |
| `app/src/pagefile.rs` | turns the page file and hibernation off for a short time when they block the space, and back on |
| `app/src/update.rs` | the app updates itself at every start from `site/dualboot.json` |
| `app/src/efi.rs` | the PC's start menu (UEFI variables) |
| `app/src/payload.rs`, `iso.rs` | what goes on the installer partition; reading the ISO |
| `app/src/download.rs` | download and checksum; **the FloppaOS version is set here** |
| `app/src/main.rs` | the window (`--demo setup`, `confirm`, `manage` ... shows a page with made-up data) |
| `app/src/check.rs` | is the drive free of errors? If Windows cannot check it while running: a check at the next start |
| `app/src/report.rs` | the report about a problem, sent only with the button (`functions/report.js` stores it in R2, folder `reports/`) |
| `app/src/mft.rs` | moves the file list ($Mft) to the front of the drive when it keeps Windows from making the drive smaller |
| `overlay/` | what changes in the live system |

## Build and test

`cargo build --release` in `app/`. GitHub Actions (`dualboot-app`) builds the .exe and runs the whole way and back on a
real Windows, with a virtual disk and with the drive that Windows itself runs from. To publish a version: run the
workflow by hand with `publish`, then put the new version, name and checksum in `site/dualboot.json` (every copy of the app updates
itself from it at its next start) and `site/index.html`. For a new FloppaOS release: update `download.rs`, and check that
`overlay/live-hook.sh` still replaces a hook that the ISO runs late (`archiso_pxe_common`).
