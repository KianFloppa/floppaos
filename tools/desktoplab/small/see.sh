#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# see.sh NAME: a picture of the whole screen
. /tmp/lenv; timeout 15 /usr/bin/python3.12 - "$1" <<'P'
import dbus, os, sys, struct
b = dbus.SessionBus(); r, w = os.pipe()
o = dbus.Interface(b.get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2"), "org.kde.KWin.ScreenShot2")
import threading; d = []
t = threading.Thread(daemon=True, target=lambda: [d.append(x) for x in iter(lambda: os.read(r, 1 << 20), b"")]); t.start()
m = o.CaptureArea(0, 0, 1920, 1080, dbus.Dictionary({}, signature="sv"), dbus.types.UnixFd(w)); os.close(w); t.join()
open("/tmp/raw", "wb").write(b"".join(d)); os.system(f"convert -size {int(m['stride'])//4}x{m['height']} -depth 8 bgra:/tmp/raw -alpha off /tmp/{sys.argv[1]}.png")
P
