# SPDX-License-Identifier: GPL-2.0-or-later
"""Shows the pages Update, Apps, Graphics card, More space and Numbers in several states and clicks their buttons: python3 test.py <folder
for pictures>. Needs PyQt6 with QML."""
import re
import sys
import tempfile
import time
from pathlib import Path
from PyQt6.QtCore import QMetaObject, QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

HERE = Path(__file__).parent
NOW = int(time.time())
UP = dict(version="0.6.15", news=["Update, Apps, Graphics card and Numbers are pages of System Settings now", "Second line " * 20], restart=False, drives=False, looked=NOW + 600, updated=NOW - 86400 * 3, found="none", names="", output="")
SOME = dict(UP, list=[{"name": "FloppaOS system", "from": "0.6.15", "to": "0.6.16"}, {"name": "Floppa Files", "from": "1.4", "to": "1.5"}, {"name": "12 other system parts", "from": "", "to": ""}], found="some", names="FloppaOS system, Floppa Files, 12 other system parts", output="mesa 1 -> 2")
APPS = dict(installed=[dict(name=n, icon="", pkg=n.lower(), desktop=n + ".desktop", note="", version=v, alone=n != "GIMP") for n, v in (("Discord", "0.0.9"), ("Floppa Browser", "1.0.8"), ("Floppa Files", "0.1.11"), ("GIMP", "3.0"), ("Steam", "1.1"), ("Epic Games", ""), ("FINALS-DATA", "1.15"))],
            missing=[dict(name=n, icon="", pkg=n.lower()) for n in ("Epic Games", "Claude", "Floppa Studio")], sets=[dict(name="Gaming", pkgs=["epic games"]), dict(name="Streaming", pkgs=["epic games", "floppa studio"])], updates={"steam": "1.2", "gimp": "3.1", "mesa": "9", "finals-data": "1.15"}, looked="some")
LIVE = dict(maker="amd", name="AMD Radeon RX 9060 XT", on=True, tuning=dict(mode="power", ready=True, step=3, levels=[[30, 0, 0]] * 3), card=dict(cap=182, most=200, normal=160, mv=0, mhz=0, busy=70, clock=2791, watts=124, heat=60, spot=84, rpm=1500))
CARD = dict(live=LIVE, can=True, on=True, runs=False, armed=False, antilag=True, pending=False, locked=False, label=False,
            rows=[["Graphics card", "AMD Radeon RX 9060 XT", "Found", "good"], ["Driver", "The newest one comes with Update FloppaOS.", "Mesa 26.3.3", "good"], ["Newest FSR", "Through GE-Proton99-1, which updates itself.", "On", "good"]],
            finals=[["Upscaling", "The game uses AMD FSR, and gets the newest FSR 4.", "FSR, Quality", "good"]],
            others=[["Cyberpunk 2077", "Stays on its own FSR 3.1: it has another Proton chosen in Steam", "", "better", "Use the newest FSR", "1091500"], ["Old One", "Only has FSR 2, which can't be raised to FSR 4", "", None, "", "11"]], without=4)
NV = dict(CARD, live=dict(LIVE, maker="nvidia", name="NVIDIA GeForce RTX 4060", card=None), can=False, on=False, antilag=None, finals=[], others=[], without=0, rows=[["Graphics card", "NVIDIA GeForce RTX 4060", "Found", "good"], ["Driver", "The newest one comes with Update FloppaOS.", "NVIDIA 620.85.02", "good"]])
DLSS = dict(NV, can=True, nv=True, on=True, antilag=False, rows=NV["rows"] + [["Newest DLSS", "Through GE-Proton99-1, which updates itself.", "On", "good"]], finals=[["Upscaling", "The game uses NVIDIA DLSS, and gets the newest one.", "DLSS, Quality", "good"], ["NVIDIA Reflex", "Less delay between your mouse and the picture.", "On", "good"]])
NUM = dict(system=5.6e9, optional=3.1e9, own=412e9, cache=2.2e9, free=530e9, used=423e9, packages=900, optional_apps=9, fresh=[["5.3 GB", "on the disk"], ["0.9 GB", "of memory at the desktop"], ["3.7 s", "from Linux starting to the login screen"], ["0 %", "processor use when idle"]],
           now=[["6.1 GB", "of memory in use, your open apps included"], ["4.2 s", "from Linux starting to the login screen, last time"]])
G = 1 << 30
ROOM = dict(drive=dict(stage="none", windows=dict(node="/dev/a3", size=700 * G, used=300 * G, mounted=[]), floppaos=dict(size=60 * G, used=20 * G), min=22 * G, max=350 * G, gap=0, trash=3 * G))
FULL = dict(drive=dict(ROOM["drive"], max=10 * G))
CLEAN = dict(ROOM, clean=dict(list=[dict(id="update", name="Old Windows updates", text="Windows does not need them any more.", size=4 * G, on=True), dict(id="game-1", name="Some Game", text="Can be installed again in Steam.", size=80 * G, on=False)]))
stage = lambda s, **k: dict(drive=dict(stage=s, after=160 * G, problem="Power was lost.", **k))
AIR = dict(name="Floppa Home", uuid="u", bssid="2C:91:AB:43:A3:C1", signal=-62, band="5 GHz", channel=36, width=80, down=866.7, up=780.0, generation=5, between=True, stay=None)
WIFI = dict(online=True, kind="wifi", radio=True, search=False, laptop=False, device="wlan0", address="192.168.178.26", router="192.168.178.1", names="192.168.178.1", v6=False, wifi="wlan0", chip="MEDIATEK Corp. MT7925 802.11be 160MHz 2x2 PCIe Wireless Network Adapter [Filogic 360]", driver="mt7925e", can=7, air=AIR,
            check=dict(driver="mt7925e", software="____000000-20260605184805", linux="7.1.4-arch1-1", waits=False, problem=None),
            near=[dict(name="Floppa Home", signal=62, safe=True, company=False, known=True, now=True, points=[["2C:91:AB:43:A3:C1", 62, "5 GHz", True, False, 5], ["50:E6:36:EC:74:27", 48, "5 GHz", False, True, 6], ["50:E6:36:EC:74:26", 55, "2.4 GHz", False, True, 6]]),
                  dict(name="Neighbour", signal=40, safe=True, company=False, known=False, now=False, points=[["AA:BB:CC:00:11:22", 40, "2.4 GHz", False]]), dict(name="Cafe", signal=20, safe=False, company=False, known=False, now=False, points=[["AA:BB:CC:00:11:23", 20, "2.4 GHz", False]])])
CABLE = dict(online=True, kind="ethernet", radio=True, search=False, laptop=False, device="enp5s0", address="192.168.178.26", router="192.168.178.1", names="192.168.178.1", v6=True, cable=2500)
LIVING = dict(on=True, cfg={m[1]: {"true": True, "false": False}.get(m[2], int(m[2]) if m[2].isdigit() else m[2]) for m in re.finditer(r'entry name="(\w+)".*?<default>(.*?)<', (HERE.parents[2] / "look/living-desktop/org.floppaos.living/contents/config/main.xml").read_text())})
LIVING["cfg"]["Color"] = "245,130,32"   # as KDE writes a color
# page, name, facts, other values, width, what has to be there, [(button, what it does)]
BAR = dict(center=False, every=False, screens=2, kill=False, size=54, edge="bottom", hide="none", glass="adaptive", floating=False, names=False, group=True, room=1, previews=True, here=False, desk=True, sound=True, wheel=0, middle=2, minimize=True, clock=True, seconds=True, date=True, day24=2, mic="small")
CLOCK = dict(clocks=[dict(id=33, where="panel", screen=0, height=54, upright=False, shortcut="", old=False, here=dict(minutes=0, code="CET", city="Berlin", utc="UTC+1"), names={"America/New_York": "New York"},
             cfg=dict(showDate=True, dateDisplayFormat=2, showSeconds=2, showLocalTimezone=False, displayTimezoneFormat=0, use24hFormat=2, dateFormat="custom", customDateFormat="d MMM yyyy", autoFontAndSize=False, fontFamily="Noto Sans", fontWeight=400, fontStyleName="Regular", boldText=False, italicText=False, fontSize=11,
                      selectedTimeZones=["Local"], lastSelectedTimezone="Local", wheelChangesTimezone=False, showWeekNumbers=False, firstDayOfWeek=-1, enabledCalendarPlugins=[], pin=False))],
             missing=False, local=dict(id="Europe/Berlin", city="Berlin"), places=[["Europe/Berlin", "Berlin", "Germany"], ["America/New_York", "New York", "United States"], ["America/Noronha", "Noronha", "Brazil"], ["Asia/Tokyo", "Tokyo", "Japan"], ["UTC", "UTC", ""]])
def clock(where={}, **k): return dict(CLOCK, clocks=[dict(CLOCK["clocks"][0], **where, cfg=dict(CLOCK["clocks"][0]["cfg"], **k))])
PLUGINS = [dict(id="alternatecalendar", name="Alternate Calendar", text="A second calendar below the days", icon="", page="file:///x.qml", module="", component=""), dict(id="astronomicalevents", name="Astronomical Events", text="Moon and seasons", icon="", page="file:///x.qml", module="", component=""), dict(id="holidaysevents", name="Holidays", text="Holidays of your region", icon="", page="file:///x.qml", module="", component="")]
ICONS = dict(size=3, room=1, lines=2, sort=0, columns=0, right=0, locked=False, previews=True, tips=False, screens=1)
POINTS = [[40, 30], [55, 42], [68, 58], [78, 80], [86, 100]]
ICOL = dict(color="E06C4C", auto=False, tile=True, back="24262B", apps=True, folders=False, accent="3DAEE9", count=26, have="floppa-terminal floppa-beats floppa-cut io.github.kianfloppa.FloppaStudio")
FANS = dict(cpu=61, heat=58, lact=False, laptop=False, can=True, zero=True, fans=[dict(id="nct6799-pwm1", name="Front", rpm=1240, percent=45, kind="own", by="cpu", points=POINTS), dict(id="nct6799-pwm2", name="Fan 2", rpm=890, percent=38, kind="bios", by="cpu", points=POINTS), dict(id="nct6799-pwm5", name="Fan 3", rpm=2100, percent=100, kind="full", by="cpu", points=[[20, 100], [40, 100], [60, 100], [80, 100], [90, 100]])],
            card=dict(id="gpu", name="Graphics card", rpm=0, percent=0, kind="bios", by="gpu", points=POINTS))
LIGHTS = dict(there=True, looked=True, all=dict(how="color", color="FF7A1A", bright=80), devices=[dict(name="Corsair Vengeance RGB DDR5", kind="DRAM", can=["off", "color", "breathe", "rainbow"], now=None), dict(name="Wooting 60HE", kind="Keyboard", can=["off", "color"], now=dict(how="off", color="FF7A1A", bright=80))])
PRO = dict(id="event3", name="Logitech PRO X 2", enabled=True, leftHanded=False, middleEmulation=False, pointerAcceleration=0, pointerAccelerationProfileFlat=True, pointerAccelerationProfileAdaptive=False, scrollFactor=1,
           naturalScroll=False, scrollOnButtonDown=False, scrollButtonLock=False)
MOUSE = dict(mice=[PRO], middle="scroll", hw=dict(found=True, name="PRO X 2", dpi=1600, dpiList=list(range(100, 32001, 50)), rate="1ms", rates=["8ms", "4ms", "2ms", "1ms", "500us", "250us", "125us"]))
LIMITS = dict(total=31900, tab=512, tabs=14, biggest=488, apps=[dict(id="browser", name="Floppa Browser", least=1024, limit=4096, cpu=0, runs=True, used=2310), dict(id="discord", name="Discord", least=512, limit=0, cpu=25, runs=True, used=640), dict(id="org.kde.dolphin", name="Floppa Files", least=256, limit=0, cpu=0, runs=True, used=140, packed=0), dict(id="steam", name="Steam", least=256, limit=0, cpu=0, runs=True, used=910, packed=210), dict(id="claude", name="Claude", least=512, limit=1500, cpu=0, runs=False, used=0)])
CASES = [("limits", "some", LIMITS, {}, 2200, ["Floppa Browser", "Not open right now.", "Limit: 1.5 GB", "Steam", "Uses 910 MB of memory now, 210 MB of it packed smaller."], [("Change", ""), ("3 GB", "tell --set browser 3072"), ("256 MB", "tell --set tab 256"), ("10 %", "tell --set browser-cpu 10")]),
         ("mouse", "pro", MOUSE, {}, 2200, ["Logitech PRO X 2", "1600", "8000 Hz", "Normal"], [("8000 Hz", "tell --rate 125us"), ("Paste", "tell --middle paste"), ("Reversed", "tell --set event3 naturalScroll true"), ("Side buttons", "start kcmshell6")]),
         ("mouse", "two", dict(MOUSE, mice=[PRO, dict(PRO, id="event9", name="Razer Viper")], hw=dict(found=False, reason="No Logitech mouse or receiver is plugged in.")), {}, 1300, ["Razer Viper"], [("Razer Viper", ""), ("Reversed", "tell --set event9 naturalScroll true"), ("Try again", "look --hardware")]),
         ("mouse", "none", dict(mice=[], middle="scroll", hw=dict(found=False)), {}, 900, ["No mouse was found"], []),
         ("taskbar", "left", BAR, {}, 2200, ["Look", "Apps", "Clock", "Microphone", "2 monitors"], [("Center", "tell --center on"), ("Every monitor", "tell --every on"), ("Large", "tell --set size large"), ("Top", "tell --set edge top"), ("Behind windows", "tell --set hide windows"), ("Each one", "tell --set group off"), ("App volume", "tell --set wheel volume"), ("12", "tell --set hours 12"), ("Wide, with a bar", "tell --set mic wide"), ("Put everything back", "tell --set parts back")]),
         ("taskbar", "center", dict(BAR, center=True, every=True, kill=True, size=68, names=True, group=False, hide="autohide", glass="translucent"), {}, 1500, [], [("Left", "tell --center off"), ("Main one only", "tell --every off"), ("Solid", "tell --set glass solid"), ("Never", "tell --set hide never")]),
         ("taskbar", "one", dict(BAR, screens=1), {}, 900, ["One monitor"], []), ("taskbar", "missing", dict(missing=True), {}, 1500, ["No taskbar was found."], []),
         ("clock", "his", clock(), {}, 2200, ["Your clock", "This PC: Berlin", "11 pt", "Holidays"], [("Never", "tell --set all showSeconds Never"), ("As in my region", "tell --set all use24hFormat 1"), ("Beside", "tell --set all dateDisplayFormat BesideTime"), ("Long", "tell --set all dateFormat longDate"), ("Larger", "tell --set all fontSize 12"), ("Bold", "tell --set all fontWeight 700 boldText true italicText false fontStyleName Bold"), ("By city", "tell --set all displayTimezoneFormat FullText"), ("Sun", "tell --set all firstDayOfWeek 0"), ("Date and time", "start systemsettings"), ("Noto Sans", "")]),
         ("clock", "places", clock(dict(here=dict(minutes=-360, code="EST", city="New York", utc="UTC-5")), selectedTimeZones=["America/New_York", "Local", "Europe/Berlin"], lastSelectedTimezone="America/New_York", autoFontAndSize=True, dateFormat="longDate", enabledCalendarPlugins=["holidaysevents"], use24hFormat=0), {}, 1500, ["New York", "The same as this PC right now, so it is shown once", "EST"],
          [("Remove", "tell --set all lastSelectedTimezone Local selectedTimeZones Local,Europe/Berlin"), ("Choose", ""), ("My own", "tell --set all dateFormat custom")]),
         ("clock", "small", clock(), {}, 900, [], []), ("clock", "missing", dict(missing=True, clocks=[]), {}, 1500, ["There is no clock in the taskbar. The page Taskbar brings it back."], []), ("clock", "first", {}, {}, 1500, ["Looking"], []),
         ("clock", "two", dict(clock(), clocks=CLOCK["clocks"] + [dict(CLOCK["clocks"][0], id=41, where="desktop")]), {}, 1500, ["All"], [("Desktop", ""), ("Never", "tell --set 41 showSeconds Never")]),
         ("desktop", "normal", ICONS, {}, 2200, ["64 pixels", "Giant"], [("Large", "tell --set size 4"), ("Tiny", "tell --set size 0"), ("Name", "tell --set sort 1"), ("4", "tell --set lines 4"), ("Locked", "tell --set locked 1"), ("In columns, like Windows", "tell --set columns 1")]),
         ("desktop", "small", dict(ICONS, size=6, locked=True), {}, 1100, ["256 pixels"], []), ("desktop", "missing", dict(missing=True), {}, 1500, ["This desktop shows no icons. Right-click it, Desktop and Wallpaper, Layout: Folder View."], []),
         ("icons", "usual", ICOL, {}, 2200, ["How they look now", "Color", "Orange", "Background", "Apps and folders"], [("Blue", "tell --set color 4AA8FF"), ("Same as the system color", "tell --set auto on"), ("Black", "tell --set tile 000000"), ("No background", "tell --set tile off"), ("Their own colors", "tell --set apps off"), ("Choose a pack", "start kcmshell6")]),
         ("icons", "auto", dict(ICOL, auto=True, color="3DAEE9", tile=False, folders=True), {}, 1500, ["As the system"], [("Same as the system color", "tell --set auto off"), ("No background", "tell --set tile on")]),
         ("icons", "own", dict(ICOL, color="123456"), {}, 1100, ["#123456"], []), ("icons", "nothing", {}, {}, 1500, [], []),
         ("fans", "own", FANS, {}, 2200, ["Your fans", "Front", "1240 rpm", "Stands still", "Processor 61 °C, graphics card 58 °C", "61 °C, 45 %"], [("Quiet", "tell --set nct6799-pwm1 quiet"), ("The hotter one", "tell --set nct6799-pwm1 own both 40:30,55:42,68:58,78:80,86:100"), ("Which one is it?", "tell --find nct6799-pwm1")]),
         ("fans", "auto", dict(FANS, fans=[dict(x, kind="bios") for x in FANS["fans"]], can=False), {}, 1500, ["Automatic"], [("Own curve", "tell --set nct6799-pwm1 own cpu 40:30,55:42,68:58,78:80,86:100")]),
         ("fans", "card", dict(FANS, fans=[]), {}, 1500, ["Graphics card"], [("Cool", "tell --set gpu cool"), ("No", "tell --zero off")]), ("fans", "none", dict(cpu=50, fans=[], card=None, can=False, heat=0, zero=None, lact=False, laptop=True), {}, 900, ["This laptop controls its fans itself. Linux has no way to set them."], []),
         ("fans", "nothing", {}, {}, 1500, [], []),
         ("lights", "some", LIGHTS, {}, 2200, ["All lights", "Your devices", "Corsair Vengeance RGB DDR5"], [("Off", "tell --set all off FF7A1A 80"), ("Rainbow", "tell --set all rainbow FF7A1A 80"), ("Look again", "tell --scan")]),
         ("lights", "busy", dict(LIGHTS, busy="--scan"), {}, 1100, ["Looking for devices"], []), ("lights", "empty", dict(LIGHTS, devices=[], all=None), {}, 1500, ["No device with lights was found that OpenRGB knows. Some only have a button of their own."], []),
         ("lights", "install", dict(there=False, looked=False, devices=[], all=None), {}, 1500, ["Set up the lights"], [("Install", "work --install")]), ("lights", "nothing", {}, {}, 1500, [], []),
         ("living", "off", dict(on=False, cfg=LIVING["cfg"]), {}, 1500, ["Off"], [("Turn on", "tell --on")]),
         ("living", "on", LIVING, {}, 2200, ["Style", "What it shows", "FPS", "100 %"], [("Turn off", "tell --off"), ("Use a picture", "start systemsettings")]),
         ("living", "small", LIVING, {}, 1100, ["Colorful"], []),
         ("update", "none", UP, {}, 2200, ["Everything is up to date", "just now", "FloppaOS 0.6.15"], [("Check for updates", "look --check")]),
         ("update", "some", SOME, {}, 1500, ["Updates available"], [("Update now", "work --install"), ("Show details", "")]),
         ("update", "going", SOME, dict(working=True, percent=42, step="Installing 3 of 14: mesa", task=["--install"]), 1500, ["Updating FloppaOS", "Installing 3 of 14: mesa"], []),
         ("update", "restart", dict(UP, restart=True), {}, 1500, ["Restart the PC to finish"], [("Restart now", "restart")]),
         ("update", "bad", SOME, dict(problem="No room", task=["--install"]), 800, ["The update did not finish", "No room"], []),
         ("update", "report", dict(SOME, report="FloppaOS 0.6.21, update\nKernel: 7\n" + "resolving dependencies\n" * 40), dict(problem="No room", output="a\nb", task=["--install"]), 2200, ["No room"], [("Send this error to FloppaOS", "report No room"), ("Show details", "")]),
         ("update", "running", dict(UP, running=True), {}, 1500, [], [("Check for updates", "work --install --follow")]),
         ("update", "old", dict(UP, old=[dict(id="floppa-files", name="Floppa Files", icon=""), dict(id="floppa-notepad", name="Floppad", icon=""), dict(id="systemsettings", name="System Settings", icon="")]), {}, 2200,
          ["Up to date, but some open apps are not", "Floppad"], [("Restart app", "work --reopen floppa-files"), ("Restart all", "work --reopen floppa-files floppa-notepad")]),
         ("update", "never", dict(UP, looked=0, found="failed"), {}, 1500, ["never", "Could not look for updates"], []), ("update", "nothing", dict(step="Loading the package lists: 3.4 MB"), dict(looking=True), 1500, ["Looking for updates", "Loading the package lists: 3.4 MB"], []),
         ("apps", "all", APPS, {}, 2200, ["Installed", "Get apps", "1.1 → 1.2", "3.0 → 3.1, with the system update", "1.15, new build", "0.0.9"], [("Update 2 apps", "work --update steam finals-data"), ("Update", "work --update steam"), ("Uninstall", ""), ("Uninstall now", "work --remove discord"), ("Select", ""), ("Install 1 app, and waiting updates with it", "work --add epic games")]),
         ("apps", "sets", APPS, {}, 2200, ["Select a set:"], [("Streaming", ""), ("Install 2 apps, and waiting updates with it", "work --add epic games floppa studio"), ("Streaming", ""), ("Gaming", ""), ("Install 1 app, and waiting updates with it", "work --add epic games")]),
         ("apps", "good", dict(APPS, updates={"mesa": "9"}), {}, 1500, ["Apps are up to date"], []), ("apps", "full", dict(APPS, missing=[], sets=[]), {}, 1500, ["Installed"], []),
         ("apps", "going", APPS, dict(working=True, task=["--add", "steam"]), 800, ["Working"], []), ("apps", "nothing", {}, {}, 1500, ["Looking for updates"], []),
         ("amd", "amd", CARD, {}, 2200, ["AMD MODE", "On: the AMD driver, the newest FSR 4, Anti-Lag 2 in THE FINALS, tuning \"Recommended\".", "Everything is good", "4 more without FSR files", "2791 MHz"], [("Newest FSR in all Windows games", "work --off"), ("Anti-Lag 2", "work --set-antilag off"), ("Show the FSR version once", "work --show-fsr on"), ("Use the newest FSR", "work --use 1091500")]),
         ("amd", "nvidia", NV, {}, 1500, ["NVIDIA MODE", "NVIDIA GeForce RTX 4060", "NVIDIA 620.85.02"], []),
         ("amd", "dlss", DLSS, {}, 2200, ["On: NVIDIA's own driver, the newest DLSS, and Game Mode for your games."], [("Newest DLSS in all Windows games", "work --off"), ("Show the DLSS version once", "work --show-fsr on")]), ("amd", "locked", dict(CARD, locked=True), {}, 1500, ["Anti-Lag 2: on"], [("Open FINALS-DATA", "start floppaos-finals-data"), ("Overclock", "start systemsettings")]), ("amd", "nothing", {}, {}, 1500, [], []),
         ("space", "choose", ROOM, {}, 2200, ["How much more space should FloppaOS get?", "100 GB more: FloppaOS 160 GB, Windows 600 GB", "Empty trash (3.0 GB)"],
          [("I have a backup of my important files", ""), ("Start", ""), ("Cancel", ""), ("Start", ""), ("Start now", "work --do /dev/a3 start 100")]),
         ("space", "trash", ROOM, {}, 1500, [], [("Empty trash (3.0 GB)", ""), ("Delete for good", "work --do /dev/a3 empty-trash")]), ("space", "full", FULL, {}, 1500, ["Windows needs more free space first"], [("Open Windows drive", "work --open-windows /dev/a3")]),
         ("space", "clean", CLEAN, {}, 1500, [], [("Clean up Windows", "look --clean-list"), ("Delete 4.0 GB", "work --do /dev/a3 clean update")]),
         ("space", "going", ROOM, dict(working=True, percent=37, step="Running for 3:20. This step: about 4 minutes left.", output="STAGE 0\nSTAGE 1", task=["--do", "/dev/a3", "start", "100"]), 1500, ["Making room for FloppaOS", "Check the Windows drive: done", "Rehearse the move"], []),
         ("space", "new", stage("new"), {}, 1500, ["FloppaOS runs from its new place"], [("Finish", "work --do - finish")]), ("space", "copied", stage("copied"), {}, 1500, ["Restart to finish"], [("Undo", "work --do - undo"), ("Restart", "restart")]),
         ("space", "failed", stage("failed"), {}, 1500, ["Not finished yet"], [("Try again", "work --do - again")]), ("space", "making", stage("making"), {}, 800, ["That did not work"], [("Undo", "work --do - undo")]),
         ("space", "broken", dict(drive=dict(stage="none", error="The Windows drive has small errors in its list of files. Your files are most likely fine.\n\n1. Start Windows.\n2. Type  chkdsk C: /f", said="Cluster accounting failed"), report="FloppaOS 0.6.21, space\nKernel: 7\n" + "Drive\n" * 40), {}, 1500,
          ["Not possible right now"], [("Send this error to FloppaOS", "report The Windows drive has small errors"), ("Send", "send FloppaOS 0.6.21, space")]),
         ("space", "error", stage("none", error="Start Windows, choose Restart there, then try again."), {}, 1500, ["Not possible right now"], [("Restart into Windows", "work --into-windows"), ("Read again", "look --facts")]), ("space", "nothing", {}, {}, 1500, ["Reading the drive"], []),
         ("internet", "wifi", WIFI, {}, 2200, ["Your Wi-Fi", "Fair", "Names and addresses are hidden, so you can share this page.", "Wi-Fi 5", "your chip can do 7, this repeater gives 5", "Repeater", "Don't interrupt my game with searches"],
          [("Test my connection", "look --test"), ("Router, 5 GHz, Wi-Fi 6, 48 %", "tell --stay 50:E6:36:EC:74:27"), ("Show networks", ""), ("Neighbour, 40 %", ""), ("Cancel", ""), ("Cafe, 20 % (open)", "tell --join Cafe"), ("Forget", "tell --forget"), ("VPN and special settings", "start kcmshell6")]),
         ("internet", "home", dict(WIFI, test=dict(at="2C:91:AB:43:A3:C1", home=[60, 5, 4, 210], far=[60, 6, 18, 240], where="home")), {}, 1500, ["The problem is your Wi-Fi", "To your router: 4 ms, worst 210 ms, 5 of 60 packets lost"], [("Test again", "look --test")]),
         ("internet", "old", dict(WIFI, check=dict(WIFI["check"], waits=True)), {}, 1500, ["A newer driver is ready: Update FloppaOS installs it."], [("Update", "start systemsettings")]),
         ("internet", "bad", dict(WIFI, wrong="It did not connect. Is the password right?", check=dict(WIFI["check"], problem="This version loses packets.")), {}, 900, ["Known problem", "It did not connect. Is the password right?"], []),
         ("internet", "off", dict(WIFI, online=False, kind="", radio=False, air=None, near=[]), {}, 1500, ["Wi-Fi is off"], [("Turn Wi-Fi on", "tell --radio on")]),
         ("internet", "cable", CABLE, {}, 1500, ["Cable", "2.5 Gbit/s. The steadiest way to play."], []), ("internet", "nothing", {}, {}, 1500, ["Looking"], []),
         ("numbers", "numbers", NUM, {}, 2200, ["The system itself takes 5.6 GB, less than 1 % of this disk", "6.1 GB"], [("Open Apps", "start systemsettings")]), ("numbers", "nothing", {}, {}, 1500, ["Counting"], [])]


class Service(QObject):
    changed = pyqtSignal()
    wanted = pyqtSignal(str)
    done = pyqtSignal(list, bool)
    told = pyqtSignal(list)

    def __init__(self, f, more):
        super().__init__()
        self.f, self.m, self.did = f, more, []
    facts = pyqtProperty("QVariantMap", lambda s: s.f, notify=changed)
    looking = pyqtProperty(bool, lambda s: s.m.get("looking", False), notify=changed)
    working = pyqtProperty(bool, lambda s: s.m.get("working", False), notify=changed)
    percent = pyqtProperty(int, lambda s: s.m.get("percent", 0), notify=changed)
    step = pyqtProperty(str, lambda s: s.m.get("step", ""), notify=changed)
    output = pyqtProperty(str, lambda s: s.m.get("output", ""), notify=changed)
    problem = pyqtProperty(str, lambda s: s.m.get("problem", ""), notify=changed)
    task = pyqtProperty("QStringList", lambda s: s.m.get("task", []), notify=changed)

    @pyqtSlot(str)
    def look(self, what):
        self.did.append("look " + what)

    @pyqtSlot("QStringList", str)
    def tell(self, what, words):
        self.did.append("tell " + " ".join(what))

    @pyqtSlot("QStringList")
    def work(self, what):
        self.did.append("work " + " ".join(what))

    @pyqtSlot(str, "QStringList")
    def start(self, what, _):
        self.did.append("start " + what)

    @pyqtSlot(str, str)
    def report(self, what, shown):
        self.did.append(("send " + shown)[:27] if shown else ("report " + what)[:42].rstrip())

    @pyqtSlot()
    def live(self):
        pass

    @pyqtSlot()
    def restart(self):
        self.did.append("restart")


def all_items(i):
    for c in i.childItems():
        yield c
        yield from all_items(c)


def desktop_settings(made):
    # the page Clock shows the sign of the taskbar
    (made / "ClockSign.qml").write_text((HERE.parents[1] / "floppaos-clock/ui/ClockSign.qml").read_text())
    # the living desktop's page shows the desktop's own settings, with a few parts of KDE: pretend ones here
    DESK = HERE.parents[2] / "look/living-desktop/org.floppaos.living/contents/ui"
    (made / "desktop").mkdir()
    for n in ("View", "Digits", "Numbers", "Console", "Arrow", "Song"):
        (made / f"desktop/{n}.qml").write_text((DESK / f"{n}.qml").read_text())
    (made / "desktop/Settings.qml").write_text((DESK / "config.qml").read_text())
    for name, parts in {"kirigami": {"Units": "readonly property real gridUnit: 20", "Theme": 'readonly property color textColor: "#f2f2f2"; readonly property color highlightColor: "#ff9a2e"; readonly property color backgroundColor: "#0b0b0c"'},
                        "kquickcontrols": {"ColorButton": None}}.items():
        d = made / "kde/org/kde" / name
        d.mkdir(parents=True)
        lines = [f"module org.kde.{name}"]
        for part, inside in parts.items():
            if inside:
                (d / f"{part}.qml").write_text(f"pragma Singleton\nimport QtQuick\nQtObject {{ {inside} }}")
            else:
                (d / f"{part}.qml").write_text("import QtQuick\nRectangle { property string dialogTitle; implicitWidth: 40; implicitHeight: 34 }")
            lines.append(f"{'singleton ' if inside else ''}{part} 1.0 {part}.qml")
        (d / "qmldir").write_text("\n".join(lines))


def clock_parts(engine):
    # what the page Clock gets from KDE
    c = QQmlComponent(engine)
    c.setData(b'import QtQuick\nRectangle { property var plugin; color: "#222"; radius: 8 }', QUrl())
    k = QQmlComponent(engine)
    k.setData(b'import QtQuick\nRectangle { property string keys; signal chosen(string k); implicitWidth: 120; implicitHeight: 34; color: "#222"; radius: 8 }', QUrl())
    c.setParent(engine), k.setParent(engine)
    return {"plugins": PLUGINS, "pluginPage": c, "keyField": k}


app = QApplication(sys.argv[:1])
made = Path(tempfile.mkdtemp())
desktop_settings(made)
for page, name, facts, more, width, there, press in [c for c in CASES if len(sys.argv) < 3 or c[0] == sys.argv[2]]:
    f = made / f"{page.capitalize()}Page.qml"
    f.write_text((HERE / "look.qml.in").read_text().replace("@CONTENT@", (HERE.parent / page / "page.qml.in").read_text()))
    s, v, warned = Service({}, more), QQuickView(), []   # as on a real PC: first nothing, then the facts arrive
    v.engine().warnings.connect(lambda l: warned.extend(w.toString() for w in l))
    v.engine().addImportPath(str(made / "kde"))
    icon = QQmlComponent(v.engine())
    icon.setData(b'import QtQuick\nRectangle { property string source; color: "#444"; radius: 6 }', QUrl())
    v.setColor(QColor("#0b0b0c"))
    room = 1150 if width == 2200 else 0
    v.setInitialProperties({"service": s, "picture": icon, "accent": QColor("#ff9a2e"), "ink": QColor("#f2f2f2"), "dim": QColor("#a0a0a8"), "good": QColor("#3ddc84"), "wait": QColor("#f5c542"), "bad": QColor("#ff5c5c"),
                            "unit": 20, "room": room, **(clock_parts(v.engine()) if page == "clock" else {})})
    v.setSource(QUrl.fromLocalFile(str(f)))
    assert not v.errors(), [e.toString() for e in v.errors()]
    root = v.rootObject()
    root.setWidth(width)
    v.resize(width, 700)
    v.show()
    QTest.qWait(60)
    s.f = facts
    s.changed.emit()
    for _ in range(8 if room else 2):   # only when it is on the screen the layout knows how high it is at this width
        QTest.qWait(100)
        h = max(int(root.property("implicitHeight")), room)
        root.setHeight(h)
        v.resize(width, h + 10)
    QTest.qWait(100)
    assert not room or h <= room + 1, (page, name, h)   # nothing to scroll
    if more.get("problem"):   # as on a real PC: the work runs, and only then something goes wrong
        s.m = dict(more, problem="", working=True)
        s.changed.emit()
        QTest.qWait(120)
        s.m = more
        s.changed.emit()
        QTest.qWait(120)
        root.setHeight(max(int(root.property("implicitHeight")), room))
        QTest.qWait(80)
    if facts.get("live", {}).get("card"):   # two minutes of a game
        for i in range(60):
            s.f = dict(facts, live=dict(LIVE, card=dict(LIVE["card"], busy=70 + i * 7 % 23, heat=48 + i // 5, watts=110 + i * 11 % 40)))
            s.changed.emit()
        s.f = facts
        s.changed.emit()
        QTest.qWait(80)
    v.grabWindow().save(f"{sys.argv[1]}/{page}-{name}.png")
    seen = [i.property("text") for i in all_items(root) if i.isVisible() and i.property("text")]
    for text in there:
        assert text in seen, (page, name, text, seen)
    for text, what in press:
        b = [i for i in all_items(root) if i.isVisible() and i.property("text") == text and i.metaObject().indexOfSignal("clicked()") >= 0]
        assert b, (page, name, text)
        p = b[0].mapToScene(QPointF(min(b[0].width(), 40) / 2, b[0].height() / 2))
        QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y())))
        s.changed.emit()
        QTest.qWait(60)
        assert not what or s.did[-1:] == [what], (page, name, text, s.did)
    # a page that grew after a click: nothing may lie on top of something else, not even before the window knows its new height
    v.grabWindow().save(f"{sys.argv[1]}/{page}-{name}-after.png")
    for i in all_items(root):
        if i.isVisible() and i.metaObject().indexOfProperty("sayColor") >= 0:   # a Box
            assert i.height() >= i.implicitHeight() - 1, (page, name, "squeezed", i.height(), i.implicitHeight())
    if (page, name) == ("living", "small"):   # a click and a slider go out together, the color stays as it was
        there = [i for i in all_items(root) if i.metaObject().indexOfProperty("cfg_Style") >= 0][0]
        assert there.property("cfg_Color").name() == "#f58220" and there.property("cfg_Size") == 100
        there.setProperty("cfg_Style", "clock")
        there.setProperty("cfg_Size", 120)
        there.setProperty("cfg_Color", QColor("#5aa9ff"))
        QTest.qWait(400)
        assert s.did[-1:] == ["tell --set Style clock Size 120 Color #5aa9ff"], s.did
    if (page, name) == ("clock", "his"):   # a city, typed; my own date, after a moment
        def field(n): return [i for i in all_items(root) if i.isVisible() and i.property("placeholderText") == n][0]
        assert [i for i in all_items(root) if i.isVisible() and i.objectName() == "sign"][0].property("size") == 15
        field("Add a city or a country").setProperty("text", "united st")
        QTest.qWait(80)
        b = [i for i in all_items(root) if i.isVisible() and i.property("text") == "New York, United States" and i.metaObject().indexOfSignal("clicked()") >= 0][0]
        QMetaObject.invokeMethod(b, "clicked")
        assert s.did[-1:] == ["tell --set all selectedTimeZones Local,America/New_York"], s.did
        own = [i for i in all_items(root) if i.isVisible() and i.property("saved") == "d MMM yyyy"][0]
        own.setProperty("text", "dddd d")
        QMetaObject.invokeMethod(own, "editingFinished")
        QMetaObject.invokeMethod(own, "textEdited")
        v.grabWindow().save(f"{sys.argv[1]}/clock-typing.png")
        QTest.qWait(900)
        assert s.did[-1:] == ["tell --set all customDateFormat dddd d"], s.did
    if (page, name) == ("apps", "all"):   # "Uninstall" in the start menu
        s.wanted.emit("Steam.desktop")
        QTest.qWait(50)
        assert "Uninstall Steam?" in [i.property("text") for i in all_items(root) if i.isVisible()]
    assert not warned, (page, name, warned)
    v.close()
print("ok")
