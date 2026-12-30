# SPDX-License-Identifier: GPL-3.0-or-later
"""The clock's core against Qt, which KDE's clock uses: the same dates and times in many languages, formats and time zones, weeks, and is it on time?
python3 test.py <the program "clock">. Needs PyQt6."""
import json, random, subprocess, sys, time
from PyQt6.QtCore import QByteArray, QDate, QDateTime, QLocale, QTimeZone
S, L = QLocale.FormatType.ShortFormat, QLocale.FormatType.LongFormat
core = subprocess.Popen([sys.argv[1], "--lines"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); bad = 0


def ask(*what):
    core.stdin.write(json.dumps(what) + "\n"); core.stdin.flush()
    while "answer" not in (said := json.loads(core.stdout.readline())): pass
    return said["answer"]


def is_(what, now, want):
    global bad
    if now != want: bad += 1; print("FAIL", what, repr(now), "instead of", repr(want))


def words(l): return dict(months=[l.monthName(i, L) for i in range(1, 13)], months_short=[l.monthName(i, S) for i in range(1, 13)], days=[l.dayName(i or 7, L) for i in range(7)], days_short=[l.dayName(i or 7, S) for i in range(7)], am=l.amText(), pm=l.pmText(),
                          date_short=l.dateFormat(S), date_long=l.dateFormat(L), time_short=l.timeFormat(S), time_long=l.timeFormat(L), zero=l.zeroDigit(), first_day=l.firstDayOfWeek().value % 7)


random.seed(7); n = 0
PARTS = ["d", "dd", "ddd", "dddd", "M", "MM", "MMM", "MMMM", "yy", "yyyy", "h", "hh", "H", "HH", "m", "mm", "s", "ss", "AP", "ap", "'at'", "''", " ", ".", "/", ", ", "-", ":", "z", "zzz", "tt", "ttt", "y", "ddddd", "MMMMMM", "yyyyy", "x"]
for name in ("de_DE", "en_US", "en_GB", "fr_FR", "pl_PL", "ru_RU", "ja_JP", "zh_CN", "ko_KR", "ar_EG", "fa_IR", "hi_IN", "fi_FI", "tr_TR", "hu_HU"):
    l = QLocale(name); ask("words", words(l), {}, "")
    for i in range(60):
        zone = random.choice(["Europe/Berlin", "America/New_York", "Asia/Kolkata", "America/St_Johns", "Australia/Lord_Howe", "Asia/Tokyo", "Africa/Casablanca", "Pacific/Chatham", "UTC"])
        ms = random.randrange(0, 4_000_000_000_000); t = QDateTime.fromMSecsSinceEpoch(ms, QTimeZone(QByteArray(zone.encode())))
        f = "".join(random.choices(PARTS, k=random.randint(1, 7))) if i >= 3 else ["dddd, d. MMMM yyyy", "h:mm AP", "d MMM yyyy"][i]
        while "tttt" in f: f = f.replace("tttt", "t", 1).replace("t", "")   # the long names of time zones differ between versions of ICU
        ask("conf", dict(dateFormat="custom", customDateFormat=f, lastSelectedTimezone=zone, use24hFormat=random.choice([0, 1, 2]))); ask("pretend", ms)
        now = ask("now"); is_(f"{name} {zone} {t.toString()} {f!r}", now["date"], l.toString(t, f)); is_("day", now["day"], t.toString("yyyy-MM-dd")); n += 2
    for how, short in (("shortDate", S), ("longDate", L)):
        ask("conf", dict(dateFormat=how, lastSelectedTimezone="UTC")); ask("pretend", 1798604668000); is_(f"{name} {how}", ask("now")["date"], l.toString(QDateTime.fromMSecsSinceEpoch(1798604668000, QTimeZone.utc()).date(), short)); n += 1
for i in range(-9000, 40000, 11):
    d = QDate(1990, 1, 1).addDays(i); is_(d.toString("yyyy-MM-dd"), ask("day", d.toString("yyyy-MM-dd"))["week"], str(d.weekNumber()[0])); n += 1
print(f"{n} comparisons with Qt")

# on the full second, and quiet when nobody wants to know
ask("pretend", None); ask("need", 2); late = []
while len(late) < 5:
    said = json.loads(core.stdout.readline()); late.append(time.time() % 1 * 1000); is_("a tick", "tick" in said, True)
print("late:", ", ".join(f"{m:.2f} ms" for m in late)); is_("on time", max(late) < 100, True)
ask("need", 0); time.sleep(1.2); core.stdin.close(); is_("quiet", core.stdout.read(), ""); is_("ends", core.wait(3), 0)
print("ok" if not bad else f"{bad} wrong"); sys.exit(bad > 0)
