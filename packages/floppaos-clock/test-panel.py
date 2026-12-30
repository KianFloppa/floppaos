# SPDX-License-Identifier: GPL-3.0-or-later
"""Shows the calendar and the sign with the real core and made-up events, and clicks through it:
python3 test-panel.py <folder for pictures> [the program "clock"] [folder of Breeze's icons]. Needs PyQt6 with QML."""
import json, os, re, subprocess, sys, tempfile
from datetime import datetime, timezone
from pathlib import Path
from PyQt6.QtCore import QLocale, QObject, QPoint, QPointF, Qt, QUrl, pyqtProperty, pyqtSignal, pyqtSlot
from PyQt6.QtGui import QColor, QWheelEvent
from PyQt6.QtQml import QQmlComponent
from PyQt6.QtQuick import QQuickView
from PyQt6.QtTest import QTest
from PyQt6.QtWidgets import QApplication

HERE = Path(__file__).parent
out, program = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else str(HERE / "core/target/release/clock")
# what the user has: English, with a German region
CONF = dict(showDate=True, dateDisplayFormat=2, showSeconds=2, showLocalTimezone=False, displayTimezoneFormat=1, use24hFormat=2, dateFormat="custom", customDateFormat="d MMM yyyy", selectedTimeZones=["Europe/Berlin"], lastSelectedTimezone="Europe/Berlin",
            autoFontAndSize=False, fontFamily="Noto Sans", fontWeight=400, italicText=False, fontSize=11, showWeekNumbers=False, firstDayOfWeek=-1, enabledCalendarPlugins=[])
ms = lambda *a: int(datetime(*a, tzinfo=timezone.utc).timestamp() * 1000)
PLACES = ["Europe/Berlin", "America/New_York", "America/Los_Angeles", "Asia/Tokyo"]
EVENTS = {"2026-12-25": [dict(kind=0, title="Christmas Day", text="", color="", whole=True, start=ms(2026, 12, 25), end=ms(2026, 12, 25, 23, 59))],
          "2026-12-30": [dict(kind=1, title="Dentist", text="Bring the <b>card</b>, see <a href='https://example.org'>the way there</a>", color="#3ddc84", whole=False, start=ms(2026, 12, 30, 9), end=ms(2026, 12, 30, 9, 30)),
                         dict(kind=1, title="An event with a name that is much too long for one line of this small list", text="", color="#ff5c5c", whole=False, start=ms(2026, 12, 29, 9), end=ms(2027, 1, 3, 9)),
                         dict(kind=2, title="Take the bins out", text="", color="#f5c542", whole=True, start=ms(2026, 12, 30), end=ms(2026, 12, 30))],
          "2026-12-31": [dict(kind=1, title=f"Party {i}", text="", color="#5aa9ff", whole=False, start=ms(2026, 12, 31, 12 + i), end=ms(2026, 12, 31, 13 + i)) for i in range(8)]}


def words(l, alone=False):
    S, L = QLocale.FormatType.ShortFormat, QLocale.FormatType.LongFormat
    return dict(months=[(l.standaloneMonthName if alone else l.monthName)(i, L) for i in range(1, 13)], months_short=[l.monthName(i, S) for i in range(1, 13)], days=[l.dayName(i or 7, L) for i in range(7)], days_short=[l.dayName(i or 7, S) for i in range(7)],
                am=l.amText(), pm=l.pmText(), date_short=l.dateFormat(S), date_long=l.dateFormat(L), time_short=l.timeFormat(S), time_long=l.timeFormat(L), zero=l.zeroDigit(), first_day=l.firstDayOfWeek().value % 7)


class Clock(QObject):
    """What clock.cpp is, with the core as a program."""
    nowChanged, confChanged, timeChanged = pyqtSignal(), pyqtSignal(), pyqtSignal()

    def __init__(self, conf, region="de_DE", language="en_US", cal="KOrganizer"):
        super().__init__()
        self.core = subprocess.Popen([program, "--lines"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env={**os.environ, "FLOPPAOS_LOCALTIME": "/usr/share/zoneinfo/Europe/Berlin"})
        self.n, self.did, self.cal = {}, [], cal
        r = QLocale(region)
        self.ask(["words", words(r), words(QLocale(language), True), language])
        self.set(conf)

    @pyqtSlot("QVariantList", result="QVariant")
    def ask(self, what):
        self.core.stdin.write(json.dumps([w.toVariant() if hasattr(w, "toVariant") else w for w in what]) + "\n"); self.core.stdin.flush()
        return json.loads(self.core.stdout.readline())["answer"]

    def set(self, conf): self.c = conf; self.ask(["conf", conf]); self.at(getattr(self, "t", ms(2026, 12, 30, 4, 44, 28)))
    def at(self, t): self.t = t; self.ask(["pretend", t]); self.n = self.ask(["now"]); self.confChanged.emit(); self.nowChanged.emit(); self.timeChanged.emit()
    conf = pyqtProperty("QVariantMap", lambda s: s.c, notify=confChanged)
    now = pyqtProperty("QVariantMap", lambda s: s.n, notify=nowChanged)
    calendar = pyqtProperty(str, lambda s: s.cal, notify=confChanged)
    @pyqtSlot()
    def openCalendar(self): self.did.append("calendar")
    @pyqtSlot(str)
    def open(self, page): self.did.append(page)


class Events(QObject):
    """What events.cpp is, with made-up add-ons."""
    daysChanged, pluginsChanged, onChanged = pyqtSignal(), pyqtSignal(), pyqtSignal()
    def __init__(self, other=False):
        super().__init__(); self.p, self.o, self.shown = [], False, []
        self.d = {k: dict(dots=[e["color"] for e in l] if len(l) <= 5 else [], count=len(l), small="", tip="") for k, l in EVENTS.items()}
        if other:
            for i in range(1, 32): self.d.setdefault(f"2026-12-{i:02}", dict(dots=[], count=0)).update(small=str(i + 9) if i != 25 else "Christmas Day", tip=f"Day {i + 9} of another month")
    days = pyqtProperty("QVariantMap", lambda s: s.d, notify=daysChanged)
    def setp(self, v): self.p = v
    def seto(self, v): self.o = v
    plugins = pyqtProperty("QStringList", lambda s: s.p, setp, notify=pluginsChanged)
    on = pyqtProperty(bool, lambda s: s.o, seto, notify=onChanged)
    @pyqtSlot(str)
    def show(self, first): self.shown.append(first)
    @pyqtSlot(str, result="QVariantList")
    def of(self, day): return EVENTS.get(day, [])


app = QApplication(sys.argv[:1]); bad = []
own = Path(tempfile.mkdtemp())
if len(sys.argv) > 3:       # Breeze's icons in the color of the words, as KDE shows them
    for f in Path(sys.argv[3]).glob("*/22/*-symbolic.svg"): f.exists() and (own / f.name).write_text(re.sub(r"color: *#[0-9a-f]{6}", "color:#f2f2f2", f.read_text()))
LOOK = '''import QtQuick
Look { u: 19; accent: "%s"; slow: 60; picture: Component { Item { property string source
    readonly property bool there: %s.includes(source)
    Image { visible: parent.there; anchors.fill: parent; source: parent.there ? "file://%s/" + parent.source + ".svg" : ""; sourceSize: Qt.size(64, 64); mipmap: true }
    Rectangle { visible: !parent.there; anchors.fill: parent; radius: width * 0.2; color: "#777" } } } }''' % ("%s", json.dumps([f.stem for f in own.iterdir()]), own)


def items(i):
    for c in i.childItems(): yield c; yield from items(c)


def show(clock, events=None, w=0, h=0, accent="#3daee9", u=19):
    v = QQuickView(); v.setColor(QColor("#0b0b0c")); v.setResizeMode(QQuickView.ResizeMode.SizeRootObjectToView)
    c = QQmlComponent(v.engine()); c.setData((LOOK % accent).replace("u: 19", f"u: {u}").encode(), QUrl.fromLocalFile(str(HERE / "ui/x.qml"))); look = c.create(); assert look, c.errorString()
    events = events or Events()
    for o in (look, clock, events): o.setParent(v)
    v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
    v.setInitialProperties({"clock": clock, "events": events, "look": look}); v.setSource(QUrl.fromLocalFile(str(HERE / "ui/ClockPanel.qml"))); assert not v.errors(), [e.toString() for e in v.errors()]
    v._keep = (c, look, clock, events); r = v.rootObject(); v.resize(w or int(r.implicitWidth()), h or int(r.implicitHeight())); v.show(); v.requestActivate(); QTest.qWait(250)
    return v, r


def plain(x): return x.toVariant() if hasattr(x, "toVariant") else x
def click(v, text):
    l = [i for i in items(v.rootObject()) if i.isVisible() and i.metaObject().indexOfSignal("clicked()") >= 0 and i.property("text") == text] or \
        [i for i in items(v.rootObject()) if i.isVisible() and i.isEnabled() and i.metaObject().indexOfProperty("mark") >= 0 and plain(i.property("one"))["id"] == text]
    assert l, text
    p = l[0].mapToScene(QPointF(l[0].width() / 2, l[0].height() / 2)); QTest.mouseClick(v, Qt.MouseButton.LeftButton, Qt.KeyboardModifier.NoModifier, QPoint(int(p.x()), int(p.y()))); QTest.qWait(160)


def title(v): return next(i for i in items(v.rootObject()) if i.objectName() == "title").property("text")
def shot(v, n): QTest.qWait(60); v.grabWindow().save(f"{out}/{n}.png")
def key(v, k, m=Qt.KeyboardModifier.NoModifier): QTest.keyClick(v, k, m); QTest.qWait(110)


c = Clock(CONF); v, r = show(c); K = Qt.Key
assert (title(v), c.n["time"], c.n["date"], r.property("chosen")) == ("December 2026", "05:44:28", "30 Dez. 2026", "2026-12-30"), (title(v), c.n)
shot(v, "days")
click(v, "Next month"); assert title(v) == "January 2027"; click(v, "Previous month"); click(v, "Previous month"); assert title(v) == "November 2026"
shot(v, "days-november"); click(v, "Today"); assert title(v) == "December 2026"
click(v, "2026-12-10"); assert r.property("chosen") == "2026-12-10"; shot(v, "days-chosen")
click(v, "2027-01-03"); assert (title(v), r.property("chosen")) == ("January 2027", "2027-01-03")
click(v, "Months"); assert title(v) == "2027"; click(v, "Previous year"); shot(v, "months"); click(v, "2026-03"); assert (title(v), r.property("kind")) == ("March 2026", "days")
click(v, "Years"); assert title(v) == "2020 \u2013 2029"; shot(v, "years"); click(v, "Next ten years"); assert title(v) == "2030 \u2013 2039"; click(v, "2031"); assert (title(v), r.property("kind")) == ("2031", "months")
click(v, "Today"); assert title(v) == "December 2026"
for k, d in ((K.Key_Right, "2026-12-31"), (K.Key_Right, "2027-01-01"), (K.Key_Up, "2026-12-25"), (K.Key_PageDown, "2027-01-25"), (K.Key_Down, "2027-02-01"), (K.Key_PageUp, "2027-01-01"), (K.Key_Left, "2026-12-31"), (K.Key_Home, "2026-12-30"), (K.Key_Left, "2026-12-29")):
    key(v, k); assert r.property("chosen") == d, (d, r.property("chosen"))
assert title(v) == "December 2026"; shot(v, "keyboard")
key(v, K.Key_PageDown, Qt.KeyboardModifier.ControlModifier); assert r.property("chosen") == "2027-12-29"; key(v, K.Key_Home)
for d, t in ((-120, "January 2027"), (-60, "January 2027"), (-60, "February 2027"), (240, "December 2026")):
    app.sendEvent(v, QWheelEvent(QPointF(200, 250), QPointF(200, 250), QPoint(), QPoint(0, d), Qt.MouseButton.NoButton, Qt.KeyboardModifier.NoModifier, Qt.ScrollPhase.NoScrollPhase, False)); QTest.qWait(150); assert title(v) == t, (d, title(v))
click(v, "Clock settings"); assert c.did == ["kcm_floppaos_clock"]
pins = []; r.pin.connect(lambda on: pins.append(on)); click(v, "Keep open"); assert pins == [True]; r.setProperty("pinned", True); shot(v, "pinned")
# midnight while it is open
c.at(ms(2026, 12, 31, 23, 0, 0)); QTest.qWait(150); assert (r.property("today"), r.property("chosen"), title(v)) == ("2027-01-01", "2027-01-01", "January 2027"), (r.property("chosen"), title(v)); c.at(ms(2026, 12, 30, 4, 44, 28)); v.close()

for n, conf, w, h, u, other in (("events", dict(enabledCalendarPlugins=["x"]), 0, 0, 19, False), ("events-places", dict(enabledCalendarPlugins=["x"], selectedTimeZones=PLACES, showWeekNumbers=True), 0, 0, 19, False), ("places", dict(selectedTimeZones=["Local"] + PLACES), 0, 0, 19, False),
                                ("weeks-sunday", dict(showWeekNumbers=True, firstDayOfWeek=0), 0, 0, 19, False), ("small", dict(showWeekNumbers=True), 17 * 18, 18 * 18, 18, False), ("large", dict(enabledCalendarPlugins=["x"], selectedTimeZones=PLACES[:2]), 1300, 800, 19, False),
                                ("other-calendar", dict(enabledCalendarPlugins=["x"]), 0, 0, 19, True), ("events-small", dict(enabledCalendarPlugins=["x"], selectedTimeZones=PLACES, showWeekNumbers=True), 32 * 18, 18 * 18, 18, False)):
    c = Clock(dict(CONF, **conf)); e = Events(other); v, r = show(c, e, w, h, u=u); shot(v, n)
    if n == "events":
        assert e.o and e.p == ["x"] and e.shown[-1] == "2026-11-30"; click(v, "2026-12-31"); shot(v, "events-many"); click(v, "2026-12-01"); shot(v, "events-none"); click(v, "Add"); assert c.did == ["calendar"]
    if n == "places": click(v, "Switch"); assert c.did == ["kcm_clock"]
    v.close()
for n, region, language, accent in (("german", "de_DE", "de_DE", "#ee7a2a"), ("american", "en_US", "en_US", "#f5c542"), ("arabic", "ar_EG", "ar_EG", "#3daee9")):
    c = Clock(dict(CONF, enabledCalendarPlugins=["x"], selectedTimeZones=PLACES, use24hFormat=1), region, language); v, r = show(c, accent=accent); shot(v, n); v.close()

# the sign: every way to show it, in a small, a normal and a large taskbar
cases = [("his", {}), ("beside", dict(dateDisplayFormat=1)), ("adaptive", dict(dateDisplayFormat=0)), ("no date", dict(showDate=False)), ("automatic", dict(autoFontAndSize=True)), ("place", dict(lastSelectedTimezone="Asia/Tokyo", displayTimezoneFormat=0)), ("only place", dict(showDate=False, lastSelectedTimezone="Asia/Tokyo")), ("12", dict(use24hFormat=0, showSeconds=1)), ("bold", dict(fontWeight=700, italicText=True, fontSize=14, dateFormat="longDate"))]
v = QQuickView(); v.setColor(QColor("#000000")); rows = []; v.engine().warnings.connect(lambda l: bad.extend(e.toString() for e in l))
for high in (28, 40, 54, 84):
    rows.append("Row { spacing: 26; " + "".join(f'Rectangle {{ color: "#222"; width: s{high}_{i}.implicitWidth; height: {high}; ClockSign {{ id: s{high}_{i}; objectName: "{n} {high}"; anchors.fill: parent; plain.family: "Noto Sans"; plain.pixelSize: 13; now: ({json.dumps((k := Clock(dict(CONF, **m))).n)}); time: now.time; conf: ({json.dumps(k.c)}) }} }}' for i, (n, m) in enumerate(cases)) + "}")
side = "Row { spacing: 26; " + "".join(f'Rectangle {{ color: "#222"; width: {w}; height: t{w}{i}.implicitHeight + 6; ClockSign {{ id: t{w}{i}; anchors.fill: parent; kind: 1; plain.family: "Noto Sans"; plain.pixelSize: 13; now: ({json.dumps((k := Clock(dict(CONF, **m))).n)}); time: now.time; conf: ({json.dumps(k.c)}) }} }}' for w in (40, 54, 84) for i, (n, m) in enumerate(cases[:6:5])) + \
    "".join(f'Rectangle {{ color: "#222"; width: {w}; height: {h}; ClockSign {{ anchors.fill: parent; kind: 2; plain.family: "Noto Sans"; plain.pixelSize: 13; now: ({json.dumps((k := Clock(CONF)).n)}); time: now.time; conf: ({json.dumps(k.c)}) }} }}' for w, h in ((220, 90), (120, 120))) + "}"
q = QQmlComponent(v.engine()); q.setData(("import QtQuick\nColumn { padding: 14; spacing: 12\n" + "\n".join(rows + [side]) + "}").encode(), QUrl.fromLocalFile(str(HERE / "ui/y.qml"))); i = q.create(); assert i, q.errorString()
i.setParentItem(v.contentItem()); v.resize(int(i.width()), int(i.height())); v.show(); QTest.qWait(200); v.grabWindow().save(f"{out}/sign.png")
his = next(x for x in items(i) if x.objectName() == "his 54"); assert his.property("size") == 15 and his.property("dateSize") == 12, (his.property("size"), his.property("dateSize"))
print("\n".join(sorted(set(bad))) or "ok"); sys.exit(bool(bad))
