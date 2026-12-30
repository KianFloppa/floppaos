# Floppa Desktop: taskbar, tray, desktop and window manager become our own

Kian, 30 December 2026: make the taskbar, the tray, the desktop and the window manager ours, faster, core in Rust, under our name. Nothing goes to `main` before he has seen the
list of what changes and said yes. Every part is built so that KDE's own part comes back by itself when ours does not load.

## Rules for every part
- Same build as the panels that are ours already (`packages/floppaos-network`, `-bluetooth`, `-player`, `-clock`, `-notifications`): `core/` is a small Rust program (few or no crates,
  `Cargo.lock`), it holds all the logic, sleeps until something happens (no polling) and talks JSON, one line each way, on stdin/stdout. `ui/` is QML that only shows what the core says, plus the little C++
  that starts the core. `applet/` is the part of the taskbar. `test.py` tests the core with pretend services, `test-panel.py` loads the QML offscreen.
- Everything KDE's part can do must still be there, or be named in the part's report as missing. Settings the user made with KDE's part are taken over (same keys where possible, `taskbar_look.rs` writes them).
- Look: like our other panels (`Look.qml`): black, flat, grey boxes, accent only for what is on. No emoji. Texts in simple English.
- Kian, 30 December: ours, fast, our name, no original files or credit left. So the parts are written new: read KDE's source to learn what it does, copy no file and no function. Then no KDE credit is due in them. Where code of KDE is used after all (the window manager), it stays GPL with KDE's copyright lines and CREDITS.md says so: never remove those. Names the user sees say Floppa Desktop or FloppaOS. D-Bus names, file names and protocols that other programs need keep their names.
- Claims about speed only with a measurement next to them (before, after, how).
- Fallback: the scripts `one-*` only take KDE's part away when ours is complete.

## Parts and branches
| Part | Package | Branch |
|---|---|---|
| Taskbar apps, core | `packages/floppaos-tasks/core` | `fd-tasks-core` |
| Taskbar apps, what is seen | `packages/floppaos-tasks/{ui,applet}` | `fd-tasks-ui` |
| Tray | `packages/floppaos-tray` | `fd-tray` |
| Clipboard and USB drives | `packages/floppaos-clipboard`, `packages/floppaos-drives` | `fd-clip` |
| Battery, brightness, keyboard layout | `packages/floppaos-power` | `fd-power` |
| Desktop with icons | `packages/floppaos-desktop` | `fd-icons` |
| Window manager | `packages/floppaos-wm` | `fd-wm` |
| Real Plasma lab, layout, taking over, fallback | `tools/desktoplab`, `look/`, `packages/floppaos-look` | `fd-lab` |

## How the work goes (since the evening of 30 December: 5 agents, the first 8 ended before anything was pushed)
- Commit and push to the own branch after every piece that works, at least every 15 minutes, also when unfinished (first line then starts with "wip:"). At the end `docs/parts/<part>.md`: what works, what is missing compared with KDE's, what was measured, what only a real PC can show.
- Own package folders only. Changes to shared files (`quick-test.sh`, `CREDITS.md`, `CHANGELOG.md`, `VERSION`, `look/`, `floppaos-look`) are written down in the report, not made; only `fd-lab` makes them.

## Taskbar: what core and ui say to each other
Core to ui, one line for every change, always the whole state:
`{"apps":[{"id":"firefox.desktop","name":"Firefox","icon":"firefox","pinned":true,"count":3,"progress":0.4,"urgent":false,"actions":[{"id":"new-window","name":"New Window"}],"recent":[{"name":"a.txt","url":"file:///..."}],
"windows":[{"id":"<uuid of the window>","title":"...","pid":12,"active":true,"minimized":false,"maximized":false,"fullscreen":false,"above":false,"attention":false,"desktops":["<id>"],"allDesktops":false,"screen":"DP-1","canClose":true,"canMinimize":true,"canMaximize":true,"canMove":true,"canResize":true,"sound":false}]}],
"desktops":[{"id":"...","name":"Desktop 1"}],"desktop":"<id>","wrong":""}`
`count` and `progress` are left out when there are none. Order: pinned as the user put them, then others in the order they came.
Ui to core, a JSON array per line: `["activate",win]`, `["minimize",win]`, `["toggle",win]` (what a left click does), `["maximize",win]`, `["close",win]`, `["kill",win]`, `["above",win]`, `["below",win]`, `["fullscreen",win]`, `["move",win]`,
`["resize",win]`, `["desktop",win,id|"all"|"new"]`, `["launch",app]`, `["action",app,action]`, `["open",app,url]`, `["pin",app]`, `["unpin",app]`, `["order",[app,...]]`, `["place",win,x,y,w,h]` (where the icon is, for the minimize animation), `["set",{"pins":[...],"group":true,...}]`.

Launching (`launch`, `action`, `open`) is done by the C++ part of the ui with KIO, inside plasmashell (start feedback, own scope, activation): the core only gets what is about windows, pins and settings.
`place` also belongs to the C++ part: `set_minimized_geometry` needs the surface of the panel, which only plasmashell has. The core has to be named in a .desktop file with `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`, or KWin does not show it the windows.

Added by the ui (30 December), all of it optional for the core, the ui works without:
- The core starts empty. The first line of the ui is `["set",{"pins":["firefox.desktop","/home/kian/x.desktop"]}]`: names of .desktop files (or whole paths), always the whole list. The ui keeps the list in Plasma's settings (key `launchers`, as KDE's),
  turns `preferred://browser` into the app of today, and sends it again after every change and after a restart of the core. So the core stores no pins. `["pin",app]`, `["unpin",app]` are not sent by the ui, `["order",[app,...]]` is sent after a drag, only for information: the ui keeps the order.
- One core for all taskbars (all monitors) of a session. It always sends ALL windows that belong into a taskbar (not those with "skip taskbar"); which monitor, which desktop, grouping and sorting is the ui's work.
- `icon` is a name of a theme or a whole path. `id` of a window without a .desktop file: whatever stays the same for windows of one program.
- An app may say `"starting":true` (somebody else started it, no window yet).
- A window that has a sound stream may say `"sound":true` (it can be heard now), `"muted":true`, `"volume":80` (percent, left out without a stream). Commands: `["mute",win,true|false]`, `["volume",win,percent]`.
- `"can":["mute","volume","forget"]` at the top: which of these commands the core knows. `["forget",app]` forgets the recent files of an app. What is not named is not shown in the menu.
