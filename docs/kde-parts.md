# What is still KDE's (30 December 2026, read from the code and KDE's source 6.8.4)

| Part | State |
|---|---|
| Network, sound, Bluetooth, media player, clock and calendar, notifications, emoji | Ours (Rust core, own QML). `plasma-nm`, `plasma-pa` and `bluedevil` stay installed: passwords of VPNs and company networks, KDE's own sound page, files that come in over Bluetooth |
| Start menu | Ours, written new (`packages/floppaos-startmenu`): list of apps, search and pins in Rust. KDE only starts the apps (KIO) |
| Taskbar | KDE's `taskmanager`, patched: "Kill" (`packages/floppaos-taskbar`) |
| Tray itself, clipboard, USB drives, battery, brightness, keyboard layout | KDE's |
| Desktop icons | KDE's folder view; page "Desktop icons" is ours |
| Window manager | KDE's KWin, unchanged. Ours: the Alt+Tab look (`look/switcher`) and its settings. Decision: stays, games depend on it |
| Login screen, lock screen | KDE's, only black and with our pictures (`look/login-screen.sh`, `floppaos-defaults`) |
| "Open file" window of other programs, admin password window | KDE's (`xdg-desktop-portal-kde`, `polkit-kde-agent`). Floppa Files is not offered there yet |
| Passwords of programs | KDE's KWallet |

System Settings: our build of KDE's frame, 21 pages of our own (`packages/floppaos-settings`). KDE's pages that are left:
- often used: Displays, Night Light, Keyboard, Shortcuts, Touchpad, Bluetooth, Users, Autostart, Default Applications, Date & Time, Region & Language, Notifications, Screen Locking, Login Screen
- looks: Colors, Icons, Cursors, Fonts, Plasma Style, Global Theme, Window Decorations, Splash Screen, Sounds, Wallpaper, Animations
- rare: Game Controller, Drawing Tablet, Touchscreen, Virtual Keyboard, Accessibility, Desktop Effects, Window Rules, Window Behavior, Screen Edges, Virtual Desktops, Task Switcher, KWin Scripts, Activities, General Behavior, Desktop Session, File Search, Spell Check, Recent Files, KWallet

Proposed order (told Kian on 30 December): 1. Solaar out (0.6.68). 2. "Open file" window from Floppa Files. 3. Clipboard, USB, battery, brightness. 4. Often used pages, hide the rare ones.
5. Login and lock screen. He wants a closer look at the settings pages first.
