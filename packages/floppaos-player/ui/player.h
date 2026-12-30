// SPDX-License-Identifier: GPL-3.0-or-later
// Between what is seen (QML) and the core (core/, a program of its own). The taskbar and the living desktop share one core: it starts with
// the first who needs it and ends with the last.
#pragma once
#include <QElapsedTimer>
#include <QObject>
#include <QProcess>
#include <QSet>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>
#include <memory>

class Core : public QObject
{
    Q_OBJECT
public:
    Core();
    ~Core() override;
    void tell(const QVariantList &what);
    // who sees it right now: covers are only loaded then
    void look(QObject *who, bool on);
    QVariantMap state;
    // since the last line
    QElapsedTimer since;
Q_SIGNALS:
    void changed();

private:
    void start();
    void read();
    QProcess m_core;
    QTimer m_again;
    QSet<QObject *> m_who;
};

class Player : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY stateChanged)
    // it can be seen
    Q_PROPERTY(bool watch READ watch WRITE setWatch NOTIFY watchChanged)
public:
    explicit Player(QObject *parent = nullptr);
    ~Player() override;
    QVariantMap state() const { return m_core->state; }
    bool ready() const { return !m_core->state.isEmpty(); }
    bool watch() const { return m_watch; }
    void setWatch(bool on);
    // one line for the core: ["seek", 42000]
    Q_INVOKABLE void tell(const QVariantList &what) { m_core->tell(what); }
    // where in the song it is right now, in milliseconds; rate 0: it stands
    Q_INVOKABLE double position(double length, double rate) const;
Q_SIGNALS:
    void stateChanged();
    void watchChanged();

private:
    std::shared_ptr<Core> m_core;
    bool m_watch = false;
};
