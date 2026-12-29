# More space for FloppaOS

Makes FloppaOS bigger and Windows smaller **without reinstalling**, on a PC with both (set up with the
[Windows app](../dualboot/README.md)). In the start menu and in System Settings: **More space for FloppaOS**.

## How to use it

1. Shut Windows down properly first: start it, choose **Restart**, pick FloppaOS. (With "Shut down", Windows only sleeps
   and its drive can't be changed.)
2. Open **More space for FloppaOS**. **Clean up Windows** lists leftovers and Steam games on the Windows drive with their size;
   what you tick is deleted (`windows_clean.rs`, test: `test-windows-clean.py`). **Open Windows drive** shows C: in the file manager. Delete what you don't need, then
   press **Empty trash**: deleted files only free space after that.
   Leave `Windows`, `Program Files`, `Program Files (x86)` and `ProgramData` alone, or Windows and its programs stop working.
3. Pick how much more FloppaOS should get, tick the backup box, press **Start**. You can keep using the PC.
4. Restart. FloppaOS moves over before the desktop appears. This takes a few minutes.
5. Look around, then press **Finish**. The next time Windows starts, it checks its drive once.

FloppaOS has to grow by at least about as much as it uses, because a full copy of it stands next to the old one for a while.

## When it says a file can't be moved

The rehearsal tries the whole move on a throwaway copy of the Windows drive's file list before anything is changed. (Until
0.1.6 it stopped at files in very many pieces, such as long recordings: "Could not map attribute 0x80", "Numerical result out
of range". That was a false alarm of `ntfsresize`'s own dry run; the real move handles them, `tools/space-test/scattered.sh`.)
If it still names a file, delete it or move it off the Windows drive, or let Windows make itself smaller: right-click the Start
button, **Disk Management**, right-click C:, **Shrink Volume**. Leave the free space empty, choose **Restart**, pick FloppaOS and
open More space again: it uses the free space and does not touch Windows.

## Why it is done this way

The disk is `[Windows] [FloppaOS]`. A Linux file system can only grow at its end, so the free space in front of it is no
use by itself, and moving a system in place is lost if the power goes in the middle. So FloppaOS is copied into the free
space, compared file by file (content, not only date and size), started from there, and only then the old copy is deleted.

| The power goes while... | Then |
|---|---|
| Windows is made smaller | **the one risky moment**: files at the end of C: are being moved. This is why the window asks for a backup and refuses to run on battery |
| FloppaOS is copied or moved | the old copy starts as before; the window offers Undo |
| the start menu is switched (about a second) | possible that FloppaOS doesn't start; Windows does. Repair with the FloppaOS USB stick |
| (no power cut) the move at the restart stops for another reason | the old copy starts as before; **Try again** uses the finished copy, only the part at the restart runs again |
| Finish runs | press Finish again after the restart |

## Limits

UEFI and GPT, FloppaOS on one plain ext4 partition directly behind the Windows drive (that is what our installers make),
no BitLocker on C:. 15 GB stay free for Windows. Making FloppaOS smaller again is not possible with this.

## Files

`packages/floppaos-setup/`: `space.rs` (does the work, as root), `space-page.rs` (`floppaos-space`: what is behind the page More space, `packages/floppaos-settings/space`), `space-status` (reads the sizes, no
password), `floppaos-space.service` (the move at the restart, systemd's offline update mode). Log: `/run/floppaos-space.log`,
and `journalctl -b -1 -u floppaos-space` for the move. The old partition table: `/var/lib/floppaos/partitions-before.txt`.

Test: `.github/workflows/space-test.yml`. A real Windows makes a drive with 15,000 files up to its end, a page file and a
change journal; a virtual PC goes the whole way, undoes it, and loses power while moving; then a real Windows runs
`chkdsk` and compares every file.
