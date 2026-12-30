// SPDX-License-Identifier: GPL-3.0-or-later
// Between the panel (QML) and the core (core/src/lib.rs, linked in): words from Qt, the timer, what the system says about time zones and
// sleep, and the menu for copying.
#pragma once
#include <QAction>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QSocketNotifier>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

struct ClockCore;

class Clock : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    // the settings, called as KDE calls them (applet/contents/config/main.xml)
    Q_PROPERTY(QVariantMap conf MEMBER m_conf WRITE setConf NOTIFY confChanged)
    // what the taskbar shows: the time, and all that mostly stays the same (date, zone, day, how wide it can get)
    Q_PROPERTY(QString time MEMBER m_time NOTIFY timeChanged)
    Q_PROPERTY(QVariantMap now MEMBER m_now NOTIFY nowChanged)
    // how often it has to look: 0 never, 1 each minute, 2 each second
    Q_PROPERTY(int need MEMBER m_need WRITE setNeed NOTIFY needChanged)
    // can the taskbar be seen at all? Not behind a game over the whole screen
    Q_PROPERTY(bool seen MEMBER m_seen NOTIFY seenChanged)
    // the calendar program of this PC, or nothing
    Q_PROPERTY(QString calendar READ calendar NOTIFY calendarChanged)
public:
    explicit Clock(QObject *parent = nullptr);
    ~Clock() override;
    void setConf(const QVariantMap &conf);
    void setNeed(int need);
    QString calendar() const;
    Q_INVOKABLE QVariant ask(const QVariantList &what) const;
    Q_INVOKABLE void watch(QQuickItem *sign);
    Q_INVOKABLE void openCalendar() const;
    Q_INVOKABLE void open(const QString &page) const;
    // a menu in the menu: all ways to write the time and the date
    Q_INVOKABLE void copyMenu(QAction *action);
    bool eventFilter(QObject *who, QEvent *e) override;
public Q_SLOTS:
    // this PC may be somewhere else now
    void again();
    void sleeps(bool begins);
Q_SIGNALS:
    void confChanged();
    void timeChanged(); // also when only the seconds of other places moved on
    void nowChanged();
    void needChanged();
    void seenChanged();
    void calendarChanged();

private:
    void look();
    void setSeen(bool seen);
    void findWindow();
    ClockCore *m_core;
    QSocketNotifier *m_timer;
    QVariantMap m_conf, m_now;
    QString m_time;
    int m_need = 0;
    bool m_seen = true;
    QPointer<QQuickItem> m_sign;
    QPointer<QObject> m_window;
};
