// SPDX-License-Identifier: GPL-3.0-or-later
#include "player.h"
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QFile>

using namespace Qt::StringLiterals;

const auto PATH = u"/org/mpris/MediaPlayer2"_s, ROOT = u"org.mpris.MediaPlayer2"_s, PLAYER = u"org.mpris.MediaPlayer2.Player"_s, PROPS = u"org.freedesktop.DBus.Properties"_s;

Player::Player(QObject *parent)
    : QObject(parent)
{
}

void Player::setApp(const QString &app)
{
    if (app != m_app) {
        m_app = app;
        look();
        Q_EMIT appChanged();
    }
}

void Player::setPids(const QVariantList &pids)
{
    if (pids != m_pids) {
        m_pids = pids;
        look();
        Q_EMIT pidsChanged();
    }
}

void Player::look()
{
    // app and pids change together: once is enough
    if (m_soon) {
        return;
    }
    m_soon = true;
    QMetaObject::invokeMethod(this, [this] {
        m_soon = false;
        listen(false);
        m_service.clear();
        m_player.clear();
        m_song.clear();
        Q_EMIT changed();
        const int round = ++m_round;
        auto m = QDBusMessage::createMethodCall(u"org.freedesktop.DBus"_s, u"/"_s, u"org.freedesktop.DBus"_s, u"ListNames"_s);
        auto *w = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(m, 500), this);
        connect(w, &QDBusPendingCallWatcher::finished, this, [this, w, round] {
            w->deleteLater();
            const QDBusPendingReply<QStringList> r = *w;
            if (round != m_round) {
                return;
            }
            m_open = 1;
            for (const auto &name : r.isError() ? QStringList() : r.value()) {
                if (name.startsWith("org.mpris.MediaPlayer2."_L1) && !name.contains("playerctld"_L1)) {
                    ++m_open;
                    ask(name, round);
                }
            }
            done(round);
        });
    }, Qt::QueuedConnection);
}

void Player::done(int round)
{
    if (round == m_round && --m_open == 0) {
        Q_EMIT looked();
    }
}

/// the program that started this one
static int parentOf(int pid)
{
    QFile f(u"/proc/%1/stat"_s.arg(pid));
    if (!f.open(QFile::ReadOnly)) {
        return 0;
    }
    const QByteArray all = f.readAll(); // "12 (a name) S 1 ..."
    return all.mid(all.lastIndexOf(')') + 4).split(' ').value(0).toInt();
}

void Player::ask(const QString &service, int round)
{
    auto m = QDBusMessage::createMethodCall(service, PATH, PROPS, u"GetAll"_s);
    m << ROOT;
    auto *w = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(m, 500), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [this, w, service, round] {
        w->deleteLater();
        const QDBusPendingReply<QVariantMap> r = *w;
        if (round != m_round || r.isError()) {
            done(round);
            return;
        }
        const QString entry = r.value().value(u"DesktopEntry"_s).toString();
        const bool quit = r.value().value(u"CanQuit"_s).toBool();
        const QString own = m_app.section(u'/', -1).section(u".desktop"_s, 0, 0);
        if (!own.isEmpty() && !entry.compare(own, Qt::CaseInsensitive)) {
            m_quit = quit;
            take(service, round);
            return;
        }
        auto p = QDBusMessage::createMethodCall(u"org.freedesktop.DBus"_s, u"/"_s, u"org.freedesktop.DBus"_s, u"GetConnectionUnixProcessID"_s);
        p << service;
        auto *v = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(p, 500), this);
        connect(v, &QDBusPendingCallWatcher::finished, this, [this, v, service, round, quit] {
            v->deleteLater();
            const QDBusPendingReply<uint> r = *v;
            int pid = r.isError() ? 0 : int(r.value());
            // browsers play in a program below the one with the window
            for (int i = 0; i < 4 && pid > 1; ++i, pid = parentOf(pid)) {
                if (m_pids.contains(pid)) {
                    m_quit = quit;
                    take(service, round);
                    return;
                }
            }
            done(round);
        });
    });
}

void Player::take(const QString &service, int round)
{
    auto m = QDBusMessage::createMethodCall(service, PATH, PROPS, u"GetAll"_s);
    m << PLAYER;
    auto *w = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(m, 500), this);
    connect(w, &QDBusPendingCallWatcher::finished, this, [this, w, service, round] {
        w->deleteLater();
        const QDBusPendingReply<QVariantMap> r = *w;
        // of two players the one that plays now
        const bool plays = !r.isError() && r.value().value(u"PlaybackStatus"_s).toString() == "Playing"_L1;
        if (round == m_round && !r.isError() && (m_service.isEmpty() || (plays && !playing()))) {
            listen(false);
            m_service = service;
            m_player.clear();
            m_song.clear();
            listen(true);
            told(PLAYER, r.value(), {});
        }
        done(round);
    });
}

void Player::listen(bool on)
{
    if (m_service.isEmpty()) {
        return;
    }
    auto bus = QDBusConnection::sessionBus();
    if (on) {
        bus.connect(m_service, PATH, PROPS, u"PropertiesChanged"_s, this, SLOT(told(QString, QVariantMap, QStringList)));
    } else {
        bus.disconnect(m_service, PATH, PROPS, u"PropertiesChanged"_s, this, SLOT(told(QString, QVariantMap, QStringList)));
    }
}

void Player::told(const QString &interface, const QVariantMap &values, const QStringList &)
{
    if (interface != PLAYER) {
        return;
    }
    m_player.insert(values);
    if (values.contains(u"Metadata"_s)) {
        m_song = qdbus_cast<QVariantMap>(values[u"Metadata"_s]);
    }
    Q_EMIT changed();
}

void Player::press(const QString &what)
{
    if (!m_service.isEmpty()) {
        QDBusConnection::sessionBus().call(QDBusMessage::createMethodCall(m_service, PATH, what == "Quit"_L1 ? ROOT : PLAYER, what), QDBus::NoBlock);
    }
}
