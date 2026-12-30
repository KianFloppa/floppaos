# Taskbar apps, core (`packages/floppaos-tasks/core`)

One Rust program, `/usr/lib/floppaos/tasks`, crates: `dbus`, `libc`, `serde_json`. Written new; KDE's source was only read. What it says and takes: `docs/floppa-desktop.md`.

## Works
- Windows, virtual desktops, monitors straight from KWin over a small Wayland client of our own (`wire.rs`, `windows.rs`); every command of the contract, dialogs count for their window, windows can be moved to another monitor.
- Window to app (`apps.rs`): StartupWMClass, app_id, X11 class, name, renamed Flatpaks and Snaps, Chrome web apps (number or page), Steam and Proton (`steam_app_N`, `SteamAppId`; name from Steam's own files), Heroic, Wine, AppImages, Flatpak by its group, at the end the program that runs.
- Pins in KDE's words, also `preferred://browser`; `pins: null` takes them from KDE's taskbar. Order, grouping, only this desktop, only this monitor.
- Numbers, progress, "urgent" (com.canonical.Unity.LauncherEntry) with KDE's settings for badges and Do not disturb. Menu entries, last files, places of file managers, "forget last files".
- Sound, mute and loudness of a window over PipeWire's PulseAudio socket. Apps that are being started.
- Pictures of windows without an app, in `$XDG_RUNTIME_DIR/floppaos-tasks`, removed with the window.
- KWin restarts: the taskbar stays for up to 3 seconds as it was, then the new windows come. A KWin that hangs or says no: the pins stay and `wrong` says why. A taskbar that does not read gets the newest state, never a queue.

## Missing compared with KDE
- Activities (all windows and pins of all activities are shown).
- Last files come from `recently-used.xbel`, not from KDE's activity database: apps that only tell that one are missing.
- System Settings shows its fixed menu, not the pages that were used most.
- Preview pictures, minimize animation and starting apps belong to the ui (see the contract).
- Steam games without a .desktop file are pinned as `steam://rungameid/N`. KDE's own taskbar does not know such a pin, if one goes back to it.

## Measured
30 December, in the lab (2 cores shared with four other agents, load about 10, so times are rather too long). KDE's part was not measured, so nothing here says "faster than KDE". `test-kwin.py` with KWin 6.8.4 without a screen, `test.py` with a pretend KWin.

| What | Result |
|---|---|
| Memory, 3 to 4 windows | 1.2 to 1.35 MB PSS, 2.2 to 4.1 MB RSS |
| 20 s without a change | 0 ms of CPU (steps of 10 ms), woken up 0 times |
| 2000 new titles of a real window in 2.8 to 4.5 s | 11 to 18 lines, 40 to 70 ms of CPU |
| From KWin's word to our line (pretend KWin, 50 times) | middle 4 ms, longest 21 ms; 3 ms of that is waiting for what belongs together |
| From the click to the line that says so, KWin's part in it (40 times) | middle 8 to 22 ms, longest 17 to 84 ms |
| Start until the first line | 128 to 220 ms, less than 10 ms of CPU |
| Program file | about 0.9 MB |

## Tests
`cargo test` (15), `test.py`, `test-kwin.py` (as a user, not root), `test-sound.py` (needs pipewire-pulse and wireplumber, which the lab image does not have; they were added by hand).

## Needs a real PC
- Real Steam, Proton, Lutris, Heroic, Flatpak, Snap and Chrome web apps: the rules are tested with made-up files only, the ones for Flatpak groups, Heroic, AppImages and Snap's hint only in parts or not at all.
- "Being started" with a real KWin (only tested with the pretend one), scaled monitors, plugging monitors in and out, two monitors that show different desktops.
- Moving and resizing with the mouse, "above" together with games in full screen, days of running, hibernation.
