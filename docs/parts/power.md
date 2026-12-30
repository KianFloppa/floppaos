# Power sign and keyboard sign (`packages/floppaos-power`)
Two parts of the taskbar, one core: `org.floppaos.power` (instead of KDE's battery and brightness) and `org.floppaos.keyboard` (instead of KDE's keyboard layout). These are the names `desktop-switch` looks for.

**Works:** batteries of the PC and of every device UPower knows (mouse, keyboard, headset, controller ...), a word where only a word is known, a sleeping mouse is "not known" and not 0 %. A device is told of once when it gets low
(limit from the page Power, 10 %), remembered over sleep, reconnecting and a new login, until it was charged. Brightness of every monitor, wheel on the sign for all, light of the keyboard, Night Light pause, power profile and who holds one,
keep awake (also middle click), who else keeps the PC awake and "Do not let it". Layout sign: click next, wheel, list, letters or flag (KDE's setting `displayStyle`), only with two or more layouts. No sign when there is nothing to show.
When the core ends five times without a word: `floppaos-part-broken: power` / `keyboard` in the log. `one-power` does nothing when `/usr/lib/floppaos/desktop-switch` is there.

**Missing compared with KDE's:** the reminder that the battery's charging limit is on, the battery's saver switch of some laptops, dark mode and color buttons, the layout's own shortcut list in the menu.

**To decide:** PowerDevil also tells of a low device, by its own rules. `one-power` turns that message off (`/etc/xdg/powerdevil.notifyrc`), but not when `desktop-switch` is there: then both say it. The change-over should write and remove that file.

**Measured** (lab container, `test.py --measure`): 0 wake-ups and 0.00 s processor time in 20 s with nothing new; 772 kB memory of its own; everything known 26 ms after the start (middle of 20); 21 moves of a slider became 2 orders to a slow
pretend monitor. Not compared with KDE's parts.

**Tests:** `test.py` (pretend UPower, PowerDevil, KWin), `test-panel.py`, `test-broken.sh`, 7 tests in the core, and one run in a real virtual Plasma 6.8.4 with pretend services (both signs in the tray, one core for both).

**Only a real PC can show:** Kian's Logitech mouse and its numbers, monitors over DDC/CI, real power profiles, sleep that is really held back.
