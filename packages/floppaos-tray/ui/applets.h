// SPDX-License-Identifier: GPL-3.0-or-later
// The panels that live in the tray (network, sound, Bluetooth, player, notifications, and KDE's that are left). They are parts of the taskbar of
// their own, which only something can hold that is a "containment" for Plasma. The tray is one: contents/../metadata.json says so, the class for it
// comes with Plasma's library, and this loads into it what was switched on.
#pragma once
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QSet>
#include <QStringList>
#include <QVariantList>
#include <QtQmlIntegration/qqmlintegration.h>

namespace Plasma
{
class Applet;
class Containment;
}

class Applets : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QQuickItem *tray MEMBER m_tray WRITE setTray NOTIFY trayChanged)
    // those that are switched on, by their names
    Q_PROPERTY(QStringList on MEMBER m_on WRITE setOn NOTIFY onChanged)
    // those that are there now: {id, title, category, status}
    Q_PROPERTY(QVariantList list READ list NOTIFY listChanged)
public:
    explicit Applets(QObject *parent = nullptr);
    void setTray(QQuickItem *tray);
    void setOn(const QStringList &on);
    QVariantList list() const;
    // every panel on this PC that can be in a tray: {id, title, icon, category, plain (on when nobody has said anything), replaces}
    Q_INVOKABLE QVariantList all() const;
    Q_INVOKABLE QQuickItem *item(const QString &id) const;
    // its menu, with "Configure" at the end
    Q_INVOKABLE void menu(const QString &id, QQuickItem *at, int side);
Q_SIGNALS:
    void trayChanged();
    void onChanged();
    void listChanged();
    // before it is taken away
    void leaving(QQuickItem *item);

private:
    void look();
    void names(const QStringList &l);
    void sync();
    bool wanted(const QString &id) const;
    void take(Plasma::Applet *a);
    void drop(Plasma::Applet *a, bool forget);
    Plasma::Applet *applet(const QString &id) const;
    QPointer<QQuickItem> m_tray;
    QPointer<Plasma::Containment> m_home;
    QStringList m_on;
    struct Kind {
        QString title, icon, category, service;
        bool plain = false;
        QStringList replaces; // KDE's, that this one stands for
    };
    QHash<QString, Kind> m_kinds;
    QSet<QString> m_running; // services that a panel waits for (BlueZ for Bluetooth)
    QHash<QString, uint> m_numbers; // the number under which a panel keeps its settings
};
