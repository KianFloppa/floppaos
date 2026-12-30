// SPDX-License-Identifier: GPL-3.0-or-later
// The core (core/, a program of its own): one process for the desktops of all screens. Passes lines on and starts it again when it ends.
#pragma once
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QTimer>
#include <memory>

class DeskCore : public QObject
{
    Q_OBJECT
public:
    static std::shared_ptr<DeskCore> get();
    DeskCore();
    ~DeskCore() override;
    void tell(const QJsonArray &what);
    bool broken = false; // it did not start, several times in a row
Q_SIGNALS:
    void said(const QJsonObject &what);
    void started();
    void gaveUp();

private:
    void read();
    QProcess m_core;
    QTimer m_again;
    int m_failed = 0;
};
