// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panels (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends. The power sign and the
// keyboard sign are two parts of the taskbar and share one core: one QObject per sign, one process for all.
#pragma once
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>
#include <memory>

class PowerCore : public QObject
{
    Q_OBJECT
public:
    PowerCore();
    ~PowerCore() override;
    void tell(const QVariantList &what);
    QVariantMap state;
    bool awake = false; // wished here: said again to a core that had to start again
Q_SIGNALS:
    void changed();

private:
    void read();
    void note(const QString &title, const QString &text);
    QProcess m_core;
    QTimer m_again;
};

class Power : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
public:
    explicit Power(QObject *parent = nullptr);
    QVariantMap state() const { return m_core->state; }
    // one line for the core: ["bright", monitor, 40]
    Q_INVOKABLE void tell(const QVariantList &what) { m_core->tell(what); }
    // a page of System Settings
    Q_INVOKABLE void settings(const QString &page);
Q_SIGNALS:
    void stateChanged();

private:
    std::shared_ptr<PowerCore> m_core;
};
