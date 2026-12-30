# Tray, clipboard, drives (`packages/floppaos-tray`, `-clipboard`, `-drives`)
Three cores in Rust. The tray also runs as a service (`tray --watcher`), so no app's icon is lost when the taskbar starts anew.
A panel in the tray that stands for one of KDE's says so in its `metadata.json` (`X-FloppaOS-Replaces`), or the tray switches both on.

**Measured** (20 s with nothing new, GitHub's PC): each 0 wake-ups and 0 processor time; PSS tray 0.85 MB, its service 0.87 MB, clipboard 0.9 MB (after many pictures), drives 1.2 MB. First answer of clipboard and drives after 2 ms.
**Only a real PC can show:** Discord's, Steam's and OBS's icons and menus, real USB sticks and encrypted ones, passwords from a password manager that must not be kept.
