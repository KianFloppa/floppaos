// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panel (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends, and has the shortcuts.
// The program runs once for the whole taskbar, also when the panel is in it twice or its settings are open: two would keep everything twice.
#pragma once
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>
#include <memory>

class ClipboardCore : public QObject
{
    Q_OBJECT
public:
    ClipboardCore();
    ~ClipboardCore() override;
    void tell(const QVariantList &what);
    QVariantMap state;
Q_SIGNALS:
    void changed();
    void said(const QVariantMap &what);

private:
    void read();
    QProcess m_core;
    QTimer m_again;
    int m_failed = 0; // starts in a row that came to nothing
};

class Clipboard : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
public:
    explicit Clipboard(QObject *parent = nullptr);
    QVariantMap state() const { return m_core->state; }
    // one line for the core: ["use", key]
    Q_INVOKABLE void tell(const QVariantList &what);
    // the shortcuts belong to the panel: they are there when it is
    Q_INVOKABLE void listen();
Q_SIGNALS:
    void stateChanged();
    // "found" and "text"
    void said(const QVariantMap &what);
    // Meta+V
    void asked();

private:
    std::shared_ptr<ClipboardCore> m_core;
    bool m_listens = false;
};
