# SPDX-License-Identifier: GPL-3.0-or-later
"""see.py FILE: a picture of the whole screen, from KWin"""
import dbus, os, subprocess, sys, threading
b = dbus.SessionBus(); r, w = os.pipe(); d = []
t = threading.Thread(daemon=True, target=lambda: [d.append(x) for x in iter(lambda: os.read(r, 1 << 20), b"")]); t.start()
m = dbus.Interface(b.get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2"), "org.kde.KWin.ScreenShot2").CaptureWorkspace(dbus.Dictionary({}, signature="sv"), dbus.types.UnixFd(w)); os.close(w); t.join()
subprocess.run(["magick", "-size", f"{int(m['stride']) // 4}x{m['height']}", "-depth", "8", "bgra:-", "-alpha", "off", sys.argv[1]], input=b"".join(d), check=True)
