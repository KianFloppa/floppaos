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
Core to ui, one line for every change. The first line is the whole state:
`{"apps":[{"id":"firefox.desktop","name":"Firefox","icon":"firefox","pinned":true,"count":3,"progress":0.4,"urgent":false,"actions":[{"id":"new-window","name":"New Window"}],"recent":[{"name":"a.txt","url":"file:///..."}],
"windows":[{"id":"<uuid of the window>","title":"...","pid":12,"active":true,"minimized":false,"maximized":false,"fullscreen":false,"above":false,"attention":false,"desktops":["<id>"],"allDesktops":false,"screen":"DP-1","canClose":true,"canMinimize":true,"canMaximize":true,"canMove":true,"canResize":true,"sound":false}]}],
"desktops":[{"id":"...","name":"Desktop 1"}],"desktop":"<id>","wrong":""}`
After that only what is different, with `part`: `{"part":null,"apps":[{"key":"firefox.desktop","count":null,"windows":[...]}],"desktop":"<id>"}`. `part` is the order as a list of keys, or null when it is as before; an app has its `key` and the fields that changed
(null: not there any more), a new app has all of them, one that is not in `part` is gone; the other fields of the state are only there when they changed.
`count` and `progress` are left out when there are none. Order: pinned as the user put them, then others in the order they came.
Ui to core, a JSON array per line: `["activate",win]`, `["minimize",win]`, `["toggle",win]` (what a left click does), `["maximize",win]`, `["close",win]`, `["kill",win]`, `["above",win]`, `["below",win]`, `["fullscreen",win]`, `["move",win]`,
`["resize",win]`, `["desktop",win,id|"all"|"new"]`, `["launch",app]`, `["action",app,action]`, `["open",app,url]`, `["pin",app]`, `["unpin",app]`, `["order",[app,...]]`, `["place",win,x,y,w,h]` (where the icon is, for the minimize animation), `["set",{"pins":[...],"group":true,...}]`.

Launching (`launch`, `action`, `open`) is done by the C++ part of the ui with KIO, inside plasmashell (start feedback, own scope, activation): the core only gets what is about windows, pins and settings.
`place` also belongs to the C++ part: `set_minimized_geometry` needs the surface of the panel, which only plasmashell has. The core has to be named in a .desktop file with `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`, or KWin does not show it the windows.

### What the core adds to that (refined by the core, 30 December)
- One core per taskbar (it is small), because pins and what is shown belong to one taskbar. One for all works too, then `desk` and `here` stay off and the ui filters by `desktops` and `screen`.
- App, more fields: `key` (unique, the same as `id` unless `group` is off: then every window is an app of its own), `launcher` (KDE's words for a pin, `applications:firefox.desktop`, `file:///...`, `steam://rungameid/620`; empty: cannot be started or pinned), `file` (its .desktop file, or empty), `new` (false: "New Window" makes no sense: only one window, or it has an action for that), `places` (file managers: `[{"name","url","icon"}]`), `icon` is a name of the theme or a path that starts with `/`. `actions` have an `icon` too. `starting`: true while somebody starts it and it has no window yet (then an app that is not pinned is in the list without windows).
- Window, more fields: `below`, `border` (false: without a frame), `hidden` (not in recordings), `muted` (with `sound`), `ready` (has been painted, a preview works), `canFullscreen`, `canDesktop`, `canBorder`, `icon`, `volume` (percent of its loudest stream, left out without one).
- State, more fields: `pins` (all pins in KDE's words, also those whose app is not installed now: the ui stores exactly this list as `launchers` when it changed), `screens` (`[{"name":"DP-1","desktop":"<id>"}]`: each monitor can show another desktop since Plasma 6.8).
- A window asks for attention: `attention` of the window, and `urgent` of its app. A dialog is not a window of its own: its attention and being active count for the window it belongs to.
- `set` knows: `pins` (list in KDE's words; `null`: take them from KDE's taskbar), `group` (default true), `desk` (only windows of the desktop that is shown, default false), `here` (name of a monitor: only its windows, default ""), `minimize` (a click on the active window minimizes it, default true). Before the first `set` the core says nothing, so that pins do not blink. Send it once at the start, all keys together; later only what changed.
- More commands: `["desktop+",win,id]` and `["desktop-",win,id]` (on several desktops), `["show-desktop",id]`, `["screen",win,name]`, `["border",win]`, `["capture",win]`, `["mute",win,true|false]`, `["volume",win,percent up or down]`, `["forget",app]` (its recent files). `pin` also takes a launcher or the url of a .desktop file that was dropped on the taskbar. `kill`, `close` etc. take one window; for a whole app send one line for each.
- `place` is not answered by the core (see above).
- The program: `/usr/lib/floppaos/tasks`, and `core/org.floppaos.tasks.desktop` has to be installed to `/usr/share/applications/`, or KWin shows it nothing.

### What the ui does and asks for (30 December)
- One core for all taskbars of a session: the first line is `["set",{"pins":[...],"group":true,"desk":false,"here":"","minimize":true}]`, `pins` in KDE's words. Which monitor, which desktop, grouping and sorting is done by the ui. It keeps the pins itself (key `launchers`): after every change it sends the whole list, never `pin` or `unpin`, and the same first line after a restart of the core. The order belongs to each taskbar (`Tasks::m_order`: every app and, where they stand apart, every window); `["order",...]` after a drag only tells the core where a taskbar that is added later begins.
