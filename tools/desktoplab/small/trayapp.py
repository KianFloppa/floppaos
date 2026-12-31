# SPDX-License-Identifier: GPL-3.0-or-later
import subprocess, sys, time, dbus, json
T=str(__import__("pathlib").Path(__file__).resolve().parents[3] / "packages/floppaos-tray/test.py")
def app(n):
    p = subprocess.Popen([sys.executable, T, "pretend", n], stdout=subprocess.PIPE, text=True); p.stdout.readline(); return p
b = dbus.SessionBus(); do = lambda n, c: b.get_object(n, "/test", introspect=False).do(c, dbus_interface="org.floppaos.Test")
time.sleep(3); ps = [app("org.x.A"), app("org.x.B"), app("org.x.C")]
do("org.x.A", "new('a', Id='a', Title='Discord', IconName='user-available', ToolTip=dbus.Struct(('', arr([], '(iiay)'), 'Discord', '3 new messages'), signature='sa(iiay)ss'))")
do("org.x.B", "new('b', Id='b', Title='Steam', IconPixmap=arr([pix(64, 64, 255, 40, 120, 220)], '(iiay)'))")
do("org.x.C", "new('c', Id='c', Title='OBS', Status='Passive', IconName='media-record')")
while True:
    time.sleep(1); open("/tmp/told", "w").write(json.dumps({n: [do(n, "S.icons['%s'].told" % i), do(n, "S.menus['/menu'].told")] for n, i in (("org.x.A", "a"), ("org.x.B", "b"), ("org.x.C", "c"))}))
