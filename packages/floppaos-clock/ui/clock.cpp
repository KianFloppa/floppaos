// SPDX-License-Identifier: GPL-3.0-or-later
#include "clock.h"
#include <KApplicationTrader>
#include <KIO/ApplicationLauncherJob>
#include <QClipboard>
#include <QDBusConnection>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QMenu>
#include <QProcess>
#include <QQuickWindow>

using namespace Qt::StringLiterals;

extern "C" {
ClockCore *floppaclock_new();
void floppaclock_free(ClockCore *);
char *floppaclock_ask(ClockCore *, const char *);
void floppaclock_done(char *);
int floppaclock_timer(const ClockCore *);
void floppaclock_due(const ClockCore *);
}

static QJsonObject words(const QLocale &l)
{
    QJsonArray months, monthsShort, days, daysShort;
    for (int i = 1; i <= 12; ++i) {
        months << l.monthName(i);
        monthsShort << l.monthName(i, QLocale::ShortFormat);
    }
    for (int i = 0; i < 7; ++i) {
        days << l.dayName(i ? i : 7);
        daysShort << l.dayName(i ? i : 7, QLocale::ShortFormat);
    }
    return {{u"months"_s, months}, {u"months_short"_s, monthsShort}, {u"days"_s, days}, {u"days_short"_s, daysShort}, {u"am"_s, l.amText()}, {u"pm"_s, l.pmText()},
            {u"date_short"_s, l.dateFormat(QLocale::ShortFormat)}, {u"date_long"_s, l.dateFormat(QLocale::LongFormat)}, {u"time_short"_s, l.timeFormat(QLocale::ShortFormat)},
            {u"time_long"_s, l.timeFormat(QLocale::LongFormat)}, {u"zero"_s, l.zeroDigit()}, {u"first_day"_s, l.firstDayOfWeek() % 7}};
}

Clock::Clock(QObject *parent)
    : QObject(parent)
    , m_core(floppaclock_new())
    , m_timer(new QSocketNotifier(floppaclock_timer(m_core), QSocketNotifier::Read, this))
{
    // the date as the region writes it, the calendar in the language of everything else
    const QLocale region;
    const QLocale language(region.uiLanguages().value(0));
    QJsonObject titles = words(language);
    QJsonArray alone;
    for (int i = 1; i <= 12; ++i) {
        alone << language.standaloneMonthName(i);
    }
    titles[u"months"_s] = alone;
    ask({u"words"_s, words(region), titles, language.name()});
    connect(m_timer, &QSocketNotifier::activated, this, [this] {
        floppaclock_due(m_core);
        look();
    });
    auto system = QDBusConnection::systemBus();
    system.connect({}, u"/org/freedesktop/timedate1"_s, u"org.freedesktop.DBus.Properties"_s, u"PropertiesChanged"_s, this, SLOT(again()));
    system.connect(u"org.freedesktop.login1"_s, u"/org/freedesktop/login1"_s, u"org.freedesktop.login1.Manager"_s, u"PrepareForSleep"_s, this, SLOT(sleeps(bool)));
    // when the file was changed by hand: KDE watches it
    QDBusConnection::sessionBus().connect({}, {}, u"org.kde.KTimeZoned"_s, u"timeZoneChanged"_s, this, SLOT(again()));
}

Clock::~Clock()
{
    delete m_timer;
    floppaclock_free(m_core);
}

QVariant Clock::ask(const QVariantList &what) const
{
    char *said = floppaclock_ask(m_core, QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact).constData());
    // Qt reads only lists and objects
    const QVariant v = QJsonDocument::fromJson('[' + QByteArray(said) + ']').array().at(0).toVariant();
    floppaclock_done(said);
    return v;
}

void Clock::look()
{
    QVariantMap now = ask({u"now"_s}).toMap();
    m_time = now.take(u"time"_s).toString();
    if (std::exchange(m_now, now) != now) {
        Q_EMIT nowChanged();
    }
    Q_EMIT timeChanged();
}

void Clock::setConf(const QVariantMap &conf)
{
    if (std::exchange(m_conf, conf) == conf) {
        return;
    }
    ask({u"conf"_s, conf});
    look();
    Q_EMIT confChanged();
}

void Clock::setNeed(int need)
{
    if (std::exchange(m_need, need) == need) {
        return;
    }
    ask({u"need"_s, need});
    look();
    Q_EMIT needChanged();
}

void Clock::again()
{
    ask({u"again"_s});
    look();
}

void Clock::sleeps(bool begins)
{
    if (!begins) {
        ask({u"need"_s, m_need}); // counts from now on
        again();
    }
}

void Clock::watch(QQuickItem *sign)
{
    m_sign = sign;
    connect(sign, &QQuickItem::windowChanged, this, &Clock::findWindow);
    findWindow();
}

void Clock::findWindow()
{
    if (m_window) {
        m_window->removeEventFilter(this);
    }
    auto w = m_sign ? m_sign->window() : nullptr;
    m_window = w;
    if (w) {
        w->installEventFilter(this);
        setSeen(w->isExposed());
    }
}

bool Clock::eventFilter(QObject *who, QEvent *e)
{
    // behind a full screen the system asks for no more pictures, and Qt tells it with this
    if (who == m_window && (e->type() == QEvent::Expose || e->type() == QEvent::Hide || e->type() == QEvent::Show)) {
        setSeen(e->type() != QEvent::Hide && static_cast<QWindow *>(who)->isExposed());
    }
    return QObject::eventFilter(who, e);
}

void Clock::setSeen(bool seen)
{
    if (std::exchange(m_seen, seen) != seen) {
        Q_EMIT seenChanged();
    }
}

static KService::Ptr program()
{
    const auto s = KApplicationTrader::preferredService(u"text/calendar"_s);
    // not a text editor that can open them as well
    return s && s->mimeTypes().contains(u"text/calendar"_s) ? s : KService::Ptr();
}

QString Clock::calendar() const
{
    const auto s = program();
    return s ? s->name() : QString();
}

void Clock::openCalendar() const
{
    if (const auto s = program()) {
        (new KIO::ApplicationLauncherJob(s))->start();
    }
}

void Clock::open(const QString &page) const
{
    QProcess::startDetached(u"systemsettings"_s, {page});
}

void Clock::copyMenu(QAction *action)
{
    auto menu = new QMenu;
    connect(menu, &QMenu::aboutToShow, this, [this, menu] {
        menu->clear();
        const QVariantMap all = ask({u"copy"_s}).toMap();
        for (const QVariant &v : all[u"list"_s].toList()) {
            menu->addAction(v.toString().replace(u'&', u"&&"_s))->setData(v);
        }
        menu->addSeparator();
        for (const QVariant &v : all[u"other"_s].toList()) {
            const QVariantList l = v.toList();
            menu->addAction(l.value(1).toString() + u" ("_s + l.value(0).toString() + u')')->setData(l.value(1));
        }
    });
    connect(menu, &QMenu::triggered, menu, [](QAction *a) {
        qGuiApp->clipboard()->setText(a->data().toString());
        qGuiApp->clipboard()->setText(a->data().toString(), QClipboard::Selection);
    });
    connect(action, &QObject::destroyed, menu, &QObject::deleteLater);
    action->setMenu(menu);
}
