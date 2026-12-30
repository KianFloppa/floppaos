// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panel (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends, opens KDE's windows.
#pragma once
#include <QJsonDocument>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Bluetooth : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    Q_PROPERTY(bool ready MEMBER m_ready NOTIFY stateChanged)
    // the panel is open: new devices are searched only then
    Q_PROPERTY(bool watch MEMBER m_watch WRITE setWatch NOTIFY watchChanged)
public:
    explicit Bluetooth(QObject *parent = nullptr);
    ~Bluetooth() override;
    void setWatch(bool on);
    // one line for the core: ["connect", key]
    Q_INVOKABLE void tell(const QVariantList &what);
    // KDE's page in System Settings: names, blocked devices, received files
    Q_INVOKABLE void settings();
    // KDE's window that sends files to a device
    Q_INVOKABLE void send(const QString &key);
    // the files of a phone
    Q_INVOKABLE void browse(const QString &key);
Q_SIGNALS:
    void stateChanged();
    void watchChanged();
    void sound(const QVariantMap &what);

private:
    void start();
    void read();
    void note(const QString &title, const QString &text);
    void oldPhone(const QString &address, const QString &name);
    QProcess m_core;
    QTimer m_again;
    QVariantMap m_state;
    bool m_ready = false, m_watch = false;
};
