# SPDX-License-Identifier: GPL-3.0-or-later
"""Three of our apps in the tray, as far as the tray can tell: they send a picture in a loud pink, Chat with its red dot for unread words."""
import dbus, dbus.mainloop.glib, dbus.service
from gi.repository import GLib

ITEM, O = "org.kde.StatusNotifierItem", dbus.ObjectPath
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
def picture(dot):
    px = [(255, 237, 66, 69) if dot and (x - 49) ** 2 + (y - 15) ** 2 < 196 else (255, 255, 0, 255) for y in range(64) for x in range(64)]
    return dbus.Array([dbus.Struct((dbus.Int32(64), dbus.Int32(64), dbus.ByteArray(bytes(b for p in px for b in p))), signature="iiay")], signature="(iiay)")

class App(dbus.service.Object):
    def __init__(s, id, title, dot=False):
        s.bus = dbus.SessionBus(private=True); super().__init__(s.bus, "/StatusNotifierItem")
        s.p = dbus.Dictionary({"Category": "ApplicationStatus", "Id": id, "Title": title, "Status": "Active", "IconName": "", "IconPixmap": picture(dot), "ItemIsMenu": False, "Menu": O("/NO_DBUSMENU")}, signature="sv")
        s.bus.get_object("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher").RegisterStatusNotifierItem(s.bus.get_unique_name(), dbus_interface="org.kde.StatusNotifierWatcher", reply_handler=lambda: None, error_handler=print)
    @dbus.service.method("org.freedesktop.DBus.Properties", "s", "a{sv}")
    def GetAll(s, i): return s.p
    @dbus.service.method("org.freedesktop.DBus.Properties", "ss", "v")
    def Get(s, i, k): return s.p[k]

apps = [App("finals-data", "FINALS DATA"), App("floppa-launcher", "Floppa Launcher"), App("floppa-task-manager", "Floppa Task Manager", dot=True)]
GLib.MainLoop().run()
