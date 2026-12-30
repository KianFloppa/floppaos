// SPDX-License-Identifier: GPL-3.0-or-later
// The core (../core, a program of its own), once for all taskbars of a session: starts it, starts it again when it ends, passes lines on.
// What all taskbars share is here too: the order after a drag, which window was used last, which app is just starting, Meta+1..9.
#pragma once
#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QSet>
#include <QTimer>
#include <memory>

class Tasks;

class Core : public QObject
{
    Q_OBJECT
public:
    static std::shared_ptr<Core> get();
    ~Core() override;
    void tell(const QJsonArray &what);
    // as KDE writes them: "applications:firefox.desktop". Every taskbar has its own; the core knows all of them together
    void setPins(Tasks *bar, const QStringList &pins);
    const QStringList &pins() const { return m_pins; }
    void setOrder(const QStringList &apps);
    void starting(const QString &app);
    bool isStarting(const QString &app) const { return m_starting.contains(app); }
    void add(Tasks *bar);
    void remove(Tasks *bar);

    QJsonObject state;
    QStringList order; // apps as the user put them, empty: as the core says. A taskbar with other pins has an order of its own
    QHash<QString, int> used; // window: the higher, the later
    QList<Tasks *> bars;
    bool ready = false; // the core has said something
    bool broken = false; // it ended again and again
Q_SIGNALS:
    void changed();

private:
    Core();
    void start();
    void read();
    void joinPins();
    void sendPins();
    void ended();
    void key(int number); // 0-9: that app, -1 and 1000: the window before and after, -2 and 1001: move the app
    void keys();
    QProcess m_core;
    QTimer m_again, m_calm;
    QHash<Tasks *, QStringList> m_own;
    QStringList m_pins;
    bool m_hasPins = false;
    int m_fell = 0, m_count = 0;
    QHash<QString, QTimer *> m_starting;
};
