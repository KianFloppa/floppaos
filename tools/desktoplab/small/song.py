# SPDX-License-Identifier: GPL-3.0-or-later
"""A pretend player that plays a song (MPRIS2)"""
import dbus, dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True); bus = dbus.SessionBus(); name = dbus.service.BusName("org.mpris.MediaPlayer2.pretend", bus)
A = {"Identity": "Pretend player", "CanRaise": False, "CanQuit": True, "DesktopEntry": "foot"}; st = {"s": "Playing"}
def P(): return {"PlaybackStatus": st["s"], "Rate": 1.0, "Volume": 0.5, "Position": dbus.Int64(42_000_000), "CanPlay": True, "CanPause": True, "CanGoNext": True, "CanGoPrevious": True, "CanSeek": True, "CanControl": True,
    "Metadata": dbus.Dictionary({"mpris:trackid": dbus.ObjectPath("/a"), "mpris:length": dbus.Int64(180_000_000), "xesam:title": "A song for the lab", "xesam:artist": dbus.Array(["Nobody"], "s")}, signature="sv")}
class O(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties", "ss", "v")
    def Get(s, i, p): return s.GetAll(i)[p]
    @dbus.service.method("org.freedesktop.DBus.Properties", "s", "a{sv}")
    def GetAll(s, i): return P() if i.endswith("Player") else A
    @dbus.service.signal("org.freedesktop.DBus.Properties", "sa{sv}as")
    def PropertiesChanged(s, i, c, x): pass
    @dbus.service.method("org.mpris.MediaPlayer2.Player")
    def PlayPause(s): st["s"] = "Paused" if st["s"] == "Playing" else "Playing"; print("toggled", st["s"], flush=True); s.PropertiesChanged("org.mpris.MediaPlayer2.Player", {"PlaybackStatus": st["s"]}, dbus.Array([], "s"))
    Play = Pause = PlayPause
O(name, "/org/mpris/MediaPlayer2"); GLib.MainLoop().run()
