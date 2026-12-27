// SPDX-License-Identifier: GPL-3.0-or-later
// Between the pages (QML) and the core (core/src/main.rs, a program of its own): passes lines on, starts it again when it ends.
#pragma once
#include <QJsonDocument>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Sound : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap levels MEMBER m_levels NOTIFY levelsChanged)
    Q_PROPERTY(bool ready MEMBER m_ready NOTIFY stateChanged)
    // how loud everything is right now; costs a little, so only while somebody looks
    Q_PROPERTY(bool watch MEMBER m_watch WRITE setWatch NOTIFY watchChanged)
public:
    explicit Sound(QObject *parent = nullptr);
    ~Sound() override;
    void setWatch(bool on);
    // one line for the core
    Q_INVOKABLE void tell(const QString &line);
    // what a key on the keyboard does, with its sound and the bar on the screen: "increase_volume", "mute", "mic_mute"
    Q_INVOKABLE void key(const QString &name);
    Q_INVOKABLE void open(const QString &page);
Q_SIGNALS:
    void stateChanged();
    void levelsChanged();
    void watchChanged();

private:
    void start();
    void read();
    QProcess m_core;
    QTimer m_again;
    QVariantMap m_state, m_levels;
    bool m_ready = false, m_watch = false;
};
