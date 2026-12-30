// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panel (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends.
#pragma once
#include <QJsonDocument>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Network : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    Q_PROPERTY(bool ready MEMBER m_ready NOTIFY stateChanged)
    // the panel is open: searches for networks and counts the speed only then
    Q_PROPERTY(bool watch MEMBER m_watch WRITE setWatch NOTIFY watchChanged)
public:
    explicit Network(QObject *parent = nullptr);
    ~Network() override;
    void setWatch(bool on);
    // one line for the core: ["connect", key]
    Q_INVOKABLE void tell(const QVariantList &what);
    // our page in System Settings
    Q_INVOKABLE void settings();
    // KDE's page with everything: VPN, company networks
    Q_INVOKABLE void special();
    // hotels, trains: any page without encryption leads to the one where you sign in
    Q_INVOKABLE void signIn();
Q_SIGNALS:
    void stateChanged();
    void watchChanged();
    void speed(const QString &device, double down, double up);
    void share(const QVariantMap &what);
    void password(const QString &key);

private:
    void start();
    void read();
    QProcess m_core;
    QTimer m_again;
    QVariantMap m_state;
    bool m_ready = false, m_watch = false;
};
