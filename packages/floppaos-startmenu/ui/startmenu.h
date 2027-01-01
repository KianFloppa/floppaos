// SPDX-License-Identifier: GPL-3.0-or-later
// Between the start menu (QML) and its core (../core, a program of its own): passes lines on, starts it again when it ends, and starts apps the way
// the desktop does it (KIO). One program for the whole taskbar, also when there is a start button on every monitor.
#pragma once
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>
#include <memory>

class StartCore : public QObject
{
    Q_OBJECT
public:
    StartCore();
    ~StartCore() override;
    void tell(const QVariantList &what);
    QVariantMap state;
    QVariantList first; // what it is told again when it had to be started anew
Q_SIGNALS:
    void changed();
    void said(const QVariantMap &what);

private:
    void read();
    QProcess m_core;
    QTimer m_again;
    int m_failed = 0; // starts in a row that came to nothing
};

class Start : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
public:
    explicit Start(QObject *parent = nullptr);
    QVariantMap state() const { return m_core->state; }
    // one line for the core: ["pin", id, true]
    Q_INVOKABLE void tell(const QVariantList &what);
    // something from the core's lists: an app (with one of its actions), a page of the settings, a file, a web page, a command, a sum
    Q_INVOKABLE void launch(const QVariantMap &what, const QString &action = {});
    Q_INVOKABLE void show(const QString &file) const; // in its folder
    Q_INVOKABLE void settings(const QString &page) const;
    Q_INVOKABLE void home() const;
Q_SIGNALS:
    void stateChanged();
    void said(const QVariantMap &what);
    void iconsNew(); // other drawings under the same names

private Q_SLOTS:
    void newIcons(int group);

private:
    std::shared_ptr<StartCore> m_core;
};
