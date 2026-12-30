// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panel (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends, opens folders.
#pragma once
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Drives : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    // the panel is open
    Q_PROPERTY(bool watch MEMBER m_watch WRITE setWatch NOTIFY watchChanged)
    // "removable", "fixed" or "all"
    Q_PROPERTY(QString which MEMBER m_which WRITE setWhich NOTIFY watchChanged)
public:
    explicit Drives(QObject *parent = nullptr);
    ~Drives() override;
    void setWatch(bool on);
    void setWhich(const QString &which);
    // one line for the core: ["eject", key]
    Q_INVOKABLE void tell(const QVariantList &what);
Q_SIGNALS:
    void stateChanged();
    void watchChanged();
    // something was plugged in
    void plugged(const QString &key);
    // its folder was opened
    void opened();

private:
    void start();
    void read();
    QProcess m_core;
    QTimer m_again;
    QVariantMap m_state;
    QString m_which = QStringLiteral("removable");
    bool m_watch = false;
    int m_failed = 0; // starts in a row that came to nothing
};
