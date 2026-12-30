// SPDX-License-Identifier: GPL-3.0-or-later
// What an app plays (MPRIS): only there while a preview or a menu is open, nothing listens the rest of the time.
#pragma once
#include <QDBusMessage>
#include <QObject>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Player : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString app MEMBER m_app WRITE setApp NOTIFY appChanged) // name of its .desktop file
    Q_PROPERTY(QVariantList pids MEMBER m_pids WRITE setPids NOTIFY pidsChanged) // of its windows
    Q_PROPERTY(bool there READ there NOTIFY changed)
    Q_PROPERTY(bool playing READ playing NOTIFY changed)
    Q_PROPERTY(QString title READ title NOTIFY changed)
    Q_PROPERTY(QString artist READ artist NOTIFY changed)
    Q_PROPERTY(bool canNext READ canNext NOTIFY changed)
    Q_PROPERTY(bool canBack READ canBack NOTIFY changed)
    Q_PROPERTY(bool canQuit READ canQuit NOTIFY changed)
public:
    explicit Player(QObject *parent = nullptr);
    void setApp(const QString &app);
    void setPids(const QVariantList &pids);
    bool there() const { return !m_service.isEmpty() && m_player.value(QStringLiteral("CanControl"), true).toBool(); }
    bool playing() const { return m_player.value(QStringLiteral("PlaybackStatus")).toString() == QLatin1String("Playing"); }
    QString title() const { return m_song.value(QStringLiteral("xesam:title")).toString(); }
    QString artist() const { return m_song.value(QStringLiteral("xesam:artist")).toStringList().join(QStringLiteral(", ")); }
    bool canNext() const { return m_player.value(QStringLiteral("CanGoNext")).toBool(); }
    bool canBack() const { return m_player.value(QStringLiteral("CanGoPrevious")).toBool(); }
    bool canQuit() const { return m_quit; }
    // Next, Previous, PlayPause, Stop; Quit
    Q_INVOKABLE void press(const QString &what);
Q_SIGNALS:
    void appChanged();
    void pidsChanged();
    void changed();
    void looked(); // the answer is there, also when it plays nothing
private Q_SLOTS:
    void told(const QString &interface, const QVariantMap &values, const QStringList &gone);

private:
    void look();
    void ask(const QString &service, int round);
    void take(const QString &service, int round);
    void listen(bool on);
    void done(int round);
    QString m_app, m_service;
    QVariantList m_pids;
    QVariantMap m_player, m_song;
    bool m_quit = false, m_soon = false;
    int m_round = 0, m_open = 0;
};
