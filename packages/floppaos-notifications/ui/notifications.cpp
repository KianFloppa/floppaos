// SPDX-License-Identifier: GPL-3.0-or-later
#include "notifications.h"
#include <KGlobalAccel>
#include <KIO/OpenUrlJob>
#include <KShell>
#include <KWaylandExtras>
#include <KWindowSystem>
#include <QAction>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QGuiApplication>
#include <QJsonArray>
#include <QProcess>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>

using namespace Qt::StringLiterals;

Notifications::Notifications(QObject *parent)
    : QObject(parent)
{
    m_again.setSingleShot(true);
    connect(&m_again, &QTimer::timeout, this, &Notifications::link);
    connect(&m_line, &QLocalSocket::readyRead, this, &Notifications::read);
    connect(&m_line, &QLocalSocket::connected, this, [this] {
        m_tries = 0;
        m_full = m_mirrored = false;
        fullscreen();
        screens();
    });
    connect(&m_line, &QLocalSocket::disconnected, this, [this] {
        m_ready = false;
        m_popups.clear();
        m_groups.clear();
        Q_EMIT stateChanged();
        Q_EMIT popupsChanged();
        Q_EMIT groupsChanged();
        m_again.start(100);
    });
    connect(&m_line, &QLocalSocket::errorOccurred, this, [this](QLocalSocket::LocalSocketError e) {
        if (e == QLocalSocket::PeerClosedError) {
            return; // "disconnected" says it too
        }
        // it is started with the desktop. If not (just installed), once by us
        if (++m_tries == 5) {
            QProcess::startDetached(u"systemctl"_s, {u"--user"_s, u"start"_s, u"floppaos-notifications.service"_s});
        }
        m_again.start(m_tries < 30 ? 200 : 5000);
    });

    // two screens that show the same: probably a talk in front of people
    connect(qGuiApp, &QGuiApplication::screenAdded, this, [this](QScreen *s) {
        connect(s, &QScreen::geometryChanged, this, &Notifications::screens);
        screens();
    });
    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &Notifications::screens);
    for (QScreen *s : qGuiApp->screens()) {
        connect(s, &QScreen::geometryChanged, this, &Notifications::screens);
    }

    connect(qGuiApp, &QGuiApplication::focusWindowChanged, this, [this](QWindow *w) {
        if (w && w->transientParent() && !w->inherits("PlasmaQuick::PlasmaWindow")) {
            w = w->transientParent();
        }
        if (!w || w == m_other || w->objectName() == "floppaos-popups"_L1 || !(w->inherits("PlasmaQuick::PlasmaWindow") || w->inherits("PlasmaQuick::Dialog"))) {
            return; // the last one counts until it closes: it may be pinned
        }
        if (m_other) {
            m_other->disconnect(this);
        }
        m_other = w;
        connect(w, &QWindow::visibleChanged, this, &Notifications::otherChanged);
        connect(w, &QWindow::xChanged, this, &Notifications::otherChanged);
        connect(w, &QWindow::yChanged, this, &Notifications::otherChanged);
        connect(w, &QWindow::widthChanged, this, &Notifications::otherChanged);
        connect(w, &QWindow::heightChanged, this, &Notifications::otherChanged);
        Q_EMIT otherChanged();
    });

    // the names are KDE's, so that keys that somebody has set stay the same
    const auto key = [this](const QString &name, const QString &text, auto then) {
        auto *a = new QAction(this);
        a->setObjectName(name);
        a->setProperty("componentName", u"plasmashell"_s);
        a->setText(text);
        connect(a, &QAction::triggered, this, then);
        KGlobalAccel::self()->setGlobalShortcut(a, QKeySequence());
    };
    key(u"toggle do not disturb"_s, u"Toggle do not disturb"_s, [this] {
        m_byKey = true;
        tell({u"dnd-toggle"_s});
    });
    key(u"clear history"_s, u"Clear Notification History"_s, [this] {
        if (m_state[u"clear"_s].toBool()) {
            tell({u"clear"_s});
            osd(u"edit-clear-history"_s, u"Notifications cleared"_s);
        }
    });
    link();
}

void Notifications::link()
{
    if (m_line.state() == QLocalSocket::UnconnectedState) {
        const QString given = qEnvironmentVariable("FLOPPAOS_NOTIFICATIONS");
        m_line.connectToServer(given.isEmpty() ? QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + u"/floppaos-notifications/panel"_s : given);
    }
}

void Notifications::read()
{
    bool popups = false, groups = false, state = false;
    while (m_line.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_line.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            const bool before = m_state[u"dnd"_s].toMap()[u"on"_s].toBool();
            m_state = o.toVariantMap();
            m_ready = o["valid"_L1].toBool();
            if (o["v"_L1].toInt() != Version && !std::exchange(m_renewed, true)) {
                QProcess::startDetached(u"systemctl"_s, {u"--user"_s, u"restart"_s, u"floppaos-notifications.service"_s});
            }
            const bool now = o["dnd"_L1]["on"_L1].toBool();
            if (before != now && std::exchange(m_byKey, false)) {
                osd(now ? u"notifications-disabled"_s : u"notifications"_s, now ? u"Notifications off"_s : u"Notifications on"_s);
            }
            state = true;
        } else if (type == "popups"_L1) {
            m_popups = o["list"_L1].toArray().toVariantList(); // only the newest counts
            popups = true;
        } else if (type == "history"_L1) {
            m_groups = o["groups"_L1].toArray().toVariantList();
            groups = true;
        } else if (type == "note"_L1) {
            if (std::exchange(groups, false)) {
                Q_EMIT groupsChanged();
            }
            Q_EMIT noteChanged(o["note"_L1].toObject().toVariantMap());
        } else if (type == "show"_L1) {
            Q_EMIT show();
        }
    }
    if (state) {
        Q_EMIT stateChanged();
    }
    if (popups) {
        Q_EMIT popupsChanged();
    }
    if (groups) {
        Q_EMIT groupsChanged();
    }
}

void Notifications::tell(const QVariantList &what)
{
    if (m_line.state() == QLocalSocket::ConnectedState) {
        m_line.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
        m_line.flush();
    }
}

void Notifications::withToken(QQuickItem *from, const QString &app, std::function<void(const QString &)> then)
{
    if (!KWindowSystem::isPlatformWayland() || !from || !from->window()) {
        then({});
        return;
    }
    KWaylandExtras::xdgActivationToken(from->window(), app).then(this, [then](const QString &token) { then(token); });
}

void Notifications::act(QQuickItem *from, const QVariantMap &note, const QString &name)
{
    const QVariant key = note[u"k"_s];
    withToken(from, note[u"entry"_s].toString(), [this, key, name](const QString &token) { tell({u"action"_s, key, name, token}); });
}

void Notifications::openUrl(QQuickItem *from, const QString &url)
{
    withToken(from, {}, [url](const QString &token) {
        auto *job = new KIO::OpenUrlJob(QUrl(url));
        job->setStartupId(token.toUtf8());
        job->setRunExecutables(false); // a message must not start a program
        job->start();
    });
}

void Notifications::settings(QQuickItem *from, const QVariantMap &note)
{
    if (note.contains(u"gearWords"_s)) {
        act(from, note, u"settings"_s); // the app has its own
        return;
    }
    QStringList about;
    for (const auto &[key, word] : {std::pair{u"entry"_s, u"--desktop-entry"_s}, {u"rc"_s, u"--notifyrc"_s}, {u"event"_s, u"--event-id"_s}}) {
        if (const QString v = note[key].toString(); !v.isEmpty()) {
            about << word << v;
        }
    }
    QStringList with{u"kcm_notifications"_s};
    if (!about.isEmpty()) {
        with << u"--args"_s << KShell::joinArgs(about);
    }
    withToken(from, u"systemsettings"_s, [with](const QString &token) {
        QProcess p;
        QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
        env.insert(u"XDG_ACTIVATION_TOKEN"_s, token);
        p.setProcessEnvironment(env);
        p.setProgram(u"systemsettings"_s);
        p.setArguments(with);
        p.startDetached();
    });
}

void Notifications::adopt(QQuickItem *part)
{
    m_parts << part;
    connect(part, &QObject::destroyed, this, [this] {
        m_parts.removeIf([](const QPointer<QQuickItem> &p) { return p.isNull(); });
        Q_EMIT firstChanged();
    });
    Q_EMIT firstChanged();
}

void Notifications::screens()
{
    const auto all = qGuiApp->screens();
    bool same = false;
    for (qsizetype i = 0; i < all.size(); ++i) {
        for (qsizetype j = 0; j < all.size(); ++j) {
            same |= i != j && all[i]->geometry().contains(all[j]->geometry());
        }
    }
    if (std::exchange(m_mirrored, same) != same) {
        tell({u"mirrored"_s, same});
    }
}

void Notifications::track(QAbstractItemModel *windows)
{
    if (m_windows == windows) {
        return;
    }
    if (m_windows) {
        disconnect(m_windows, nullptr, this, nullptr);
    }
    m_windows = windows;
    if (windows) {
        m_fullRole = windows->roleNames().key("IsFullScreen", -1);
        connect(windows, SIGNAL(activeTaskChanged()), this, SLOT(fullscreen()));
        // names of windows change all the time: only this one matters
        connect(windows, &QAbstractItemModel::dataChanged, this, [this](const QModelIndex &, const QModelIndex &, const QList<int> &roles) {
            if (roles.isEmpty() || roles.contains(m_fullRole)) {
                fullscreen();
            }
        });
    }
    fullscreen();
}

void Notifications::fullscreen()
{
    bool is = false;
    if (m_windows) {
        QModelIndex active;
        QMetaObject::invokeMethod(m_windows, "activeTask", Qt::DirectConnection, Q_RETURN_ARG(QModelIndex, active));
        is = active.isValid() && active.data(m_fullRole).toBool();
    }
    if (std::exchange(m_full, is) != is) {
        tell({u"fullscreen"_s, is});
    }
}

QModelIndex Notifications::window(QAbstractItemModel *windows, const QString &entry) const
{
    if (!windows || entry.isEmpty()) {
        return {};
    }
    const int role = windows->roleNames().key("AppId", -1), last = windows->roleNames().key("StackingOrder", -1);
    QModelIndex best;
    for (int i = 0; i < windows->rowCount(); ++i) {
        const QModelIndex at = windows->index(i, 0);
        const QString id = at.data(role).toString();
        if ((id == entry || id == entry + u".desktop"_s) && (!best.isValid() || at.data(last).toInt() > best.data(last).toInt())) {
            best = at; // the one that was used last
        }
    }
    return best;
}

bool Notifications::hasWindow(QAbstractItemModel *windows, const QString &entry) const
{
    return window(windows, entry).isValid();
}

void Notifications::showWindow(QAbstractItemModel *windows, const QString &entry)
{
    if (const QModelIndex w = window(windows, entry); w.isValid()) {
        QMetaObject::invokeMethod(windows, "requestActivate", Q_ARG(QModelIndex, w));
    }
}

void Notifications::osd(const QString &icon, const QString &text)
{
    auto m = QDBusMessage::createMethodCall(u"org.kde.plasmashell"_s, u"/org/kde/osdService"_s, u"org.kde.osdService"_s, u"showText"_s);
    m << icon << text;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}
