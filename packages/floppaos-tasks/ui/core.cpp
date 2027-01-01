// SPDX-License-Identifier: GPL-3.0-or-later
#include "core.h"
#include "tasks.h"
#include <KGlobalAccel>
#include <QAction>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QScreen>

using namespace Qt::StringLiterals;

std::shared_ptr<Core> Core::get()
{
    static std::weak_ptr<Core> one;
    auto c = one.lock();
    if (!c) {
        c = std::shared_ptr<Core>(new Core);
        one = c;
    }
    return c;
}

Core::Core()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_TASKS", u"/usr/lib/floppaos/tasks"_s));
    m_again.setSingleShot(true);
    connect(&m_again, &QTimer::timeout, this, &Core::start);
    m_calm.setSingleShot(true);
    m_calm.setInterval(30000);
    connect(&m_calm, &QTimer::timeout, this, [this] { m_fell = 0; });
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Core::read);
    connect(&m_core, &QProcess::finished, this, &Core::ended);
    connect(&m_core, &QProcess::errorOccurred, this, [this](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    start();
    keys();
}

Core::~Core()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (m_core.state() != QProcess::NotRunning && !m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Core::start()
{
    m_core.start();
    if (m_hasPins) {
        sendPins();
    }
    m_calm.start();
}

void Core::ended()
{
    m_calm.stop();
    ++m_fell;
    if (m_fell >= 5 && !broken) {
        broken = true;
        qWarning("floppaos-part-broken: tasks"); // floppaos-desktop-switch waits for this line and brings KDE's back
        Q_EMIT changed();
    }
    // the icons stay as they were: usually it is back before anybody sees it
    m_again.start(m_fell < 3 ? 200 : m_fell < 6 ? 1500 : 10000);
}

// The first line is the whole state. Later ones have "part" and only what is different: the order (null: as before), of each app its key and
// what has changed (null: not there any more), and of the rest the same
bool Core::take(QJsonObject line)
{
    if (!line.contains("apps"_L1)) {
        return false;
    }
    if (!line.contains("part"_L1)) {
        state = line;
        ready = true;
        return true;
    }
    if (!ready) {
        return false;
    }
    const QJsonValue order = line.take("part"_L1);
    QJsonArray apps = state["apps"_L1].toArray();
    QHash<QString, qsizetype> at;
    for (qsizetype i = 0; i < apps.size(); ++i) {
        at[apps[i].toObject()["key"_L1].toString()] = i;
    }
    for (const auto &v : line.take("apps"_L1).toArray()) {
        const QJsonObject news = v.toObject();
        const QString key = news["key"_L1].toString();
        if (!at.contains(key)) {
            at[key] = apps.size();
            apps << QJsonObject();
        }
        QJsonObject app = apps[at[key]].toObject();
        for (auto i = news.begin(); i != news.end(); ++i) {
            if (i.value().isNull()) {
                app.remove(i.key());
            } else {
                app[i.key()] = i.value();
            }
        }
        apps[at[key]] = app;
    }
    if (order.isArray()) {
        QJsonArray now;
        for (const auto &k : order.toArray()) {
            if (const auto i = at.constFind(k.toString()); i != at.cend()) {
                now << apps[*i];
            }
        }
        apps = now;
    }
    state["apps"_L1] = apps;
    for (auto i = line.begin(); i != line.end(); ++i) {
        state[i.key()] = i.value();
    }
    return true;
}

void Core::read()
{
    bool news = false;
    while (m_core.canReadLine()) {
        news |= take(QJsonDocument::fromJson(m_core.readLine()).object());
    }
    if (!news) {
        return;
    }
    broken = false;
    QHash<QString, int> now;
    for (const auto &a : state["apps"_L1].toArray()) {
        const QJsonArray windows = a["windows"_L1].toArray();
        for (const auto &w : windows) {
            const QString id = w["id"_L1].toString();
            now[id] = w["active"_L1].toBool() ? ++m_count : used.value(id);
        }
        if (!windows.isEmpty()) {
            delete m_starting.take(a["id"_L1].toString());
        }
    }
    // two active ones do not exist: the last one keeps the highest number until another one is active
    used = now;
    Q_EMIT changed();
}

void Core::tell(const QJsonArray &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(what).toJson(QJsonDocument::Compact) + '\n');
    }
}

void Core::setPins(Tasks *bar, const QStringList &pins)
{
    m_own[bar] = pins;
    joinPins();
}

void Core::joinPins()
{
    // the first taskbar's as they are, then what only others have
    QStringList all;
    for (auto *b : std::as_const(bars)) {
        for (const auto &p : m_own.value(b)) {
            if (!all.contains(p)) {
                all << p;
            }
        }
    }
    if (m_hasPins && all == m_pins) {
        return;
    }
    m_pins = all;
    m_hasPins = true;
    sendPins();
    Q_EMIT changed();
}

void Core::sendPins()
{
    // which monitor, which desktop and how they are grouped is this side's work: every taskbar can be different
    tell({u"set"_s, QJsonObject{{u"pins"_s, QJsonArray::fromStringList(m_pins)}, {u"group"_s, true}, {u"desk"_s, false}, {u"here"_s, QString()}, {u"minimize"_s, true}}});
}

void Core::starting(const QString &app)
{
    if (m_starting.contains(app)) {
        return;
    }
    // a program without a window, or one that needs very long: do not wait for ever
    auto *t = new QTimer(this);
    t->setSingleShot(true);
    connect(t, &QTimer::timeout, this, [this, app] {
        if (auto *t = m_starting.take(app)) {
            t->deleteLater();
            Q_EMIT changed();
        }
    });
    t->start(8000);
    m_starting[app] = t;
    Q_EMIT changed();
}

void Core::add(Tasks *bar)
{
    bars << bar;
}

void Core::remove(Tasks *bar)
{
    bars.removeAll(bar);
    m_own.remove(bar);
    if (!bars.isEmpty()) {
        joinPins();
    }
}

void Core::keys()
{
    auto *accel = KGlobalAccel::self();
    if (qEnvironmentVariableIsSet("FLOPPAOS_TASKS_NO_KEYS")) {
        return;
    }
    // the same names as KDE's taskbar has: keys that somebody changed in System Settings stay as they are
    const auto add = [&](const QString &name, const QString &text, QKeySequence keys, int number) {
        auto *a = new QAction(text, this);
        a->setObjectName(name);
        a->setProperty("componentName", u"plasmashell"_s);
        connect(a, &QAction::triggered, this, [this, number] { key(number); });
        accel->setGlobalShortcut(a, keys);
    };
    for (int i = 0; i < 10; ++i) {
        add(u"activate task manager entry %1"_s.arg(i + 1), u"Open app %1 of the taskbar"_s.arg(i + 1), i < 9 ? QKeySequence(Qt::META | Qt::Key(Qt::Key_1 + i)) : QKeySequence(), i);
    }
    add(u"activate previous task manager entry"_s, u"Window before this one on the taskbar"_s, Qt::META | Qt::CTRL | Qt::Key_PageUp, -1);
    add(u"activate next task manager entry"_s, u"Window after this one on the taskbar"_s, Qt::META | Qt::CTRL | Qt::Key_PageDown, 1000);
    add(u"move active task to left"_s, u"Move this app to the left on the taskbar"_s, Qt::META | Qt::CTRL | Qt::SHIFT | Qt::Key_PageUp, -2);
    add(u"move active task to right"_s, u"Move this app to the right on the taskbar"_s, Qt::META | Qt::CTRL | Qt::SHIFT | Qt::Key_PageDown, 1001);
}

void Core::key(int number)
{
    if (bars.isEmpty()) {
        return;
    }
    // the taskbar where the work is: the monitor of the active window, else the main one
    QString screen;
    for (const auto &a : state["apps"_L1].toArray()) {
        for (const auto &w : a["windows"_L1].toArray()) {
            if (w["active"_L1].toBool()) {
                screen = w["screen"_L1].toString();
            }
        }
    }
    const QString main = qGuiApp->primaryScreen() ? qGuiApp->primaryScreen()->name() : QString();
    Tasks *bar = bars.first();
    for (auto *b : bars) {
        if (b->screenName() == main) {
            bar = b;
        }
    }
    for (auto *b : bars) {
        if (!screen.isEmpty() && b->screenName() == screen) {
            bar = b;
        }
    }
    bar->key(number);
}
