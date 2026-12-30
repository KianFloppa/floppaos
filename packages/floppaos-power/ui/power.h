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
    bool broken = false; // it did not start, several times in a row
    bool awake = false; // wished here: said again to a core that had to start again
Q_SIGNALS:
    void changed();
    void gaveUp();

private:
    void read();
    void note(const QString &title, const QString &text);
    QProcess m_core;
    QTimer m_again;
    int m_failed = 0;
};

class Power : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
    // which part of the taskbar this is: under this name it says that it cannot work, and KDE's part comes back (desktop-switch)
    Q_PROPERTY(QString part MEMBER m_part WRITE setPart)
public:
    explicit Power(QObject *parent = nullptr);
    QVariantMap state() const { return m_core->state; }
    // one line for the core: ["bright", monitor, 40]
    Q_INVOKABLE void tell(const QVariantList &what) { m_core->tell(what); }
    // a page of System Settings
    void setPart(const QString &part);
    Q_INVOKABLE void settings(const QString &page);
Q_SIGNALS:
    void stateChanged();

private:
    void sayBroken();
    QString m_part;
    std::shared_ptr<PowerCore> m_core;
};
