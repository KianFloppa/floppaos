// SPDX-License-Identifier: GPL-3.0-or-later
// Between what is seen (QML) and the core (core/, a service of its own): passes lines on, and comes back when the service was restarted.
// Also what only a part of the taskbar can do: which window is in fullscreen, bringing an app to the front, the two keys of KDE's.
#pragma once
#include <QAbstractItemModel>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalSocket>
#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QTimer>
#include <QVariantMap>
#include <QWindow>
#include <QtQmlIntegration/qqmlintegration.h>

// One for all taskbars of the desktop
class Notifications : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    Q_PROPERTY(QVariantList popups MEMBER m_popups NOTIFY popupsChanged)
    Q_PROPERTY(QVariantList groups MEMBER m_groups NOTIFY groupsChanged)
    Q_PROPERTY(bool ready MEMBER m_ready NOTIFY stateChanged)
    // the part of the taskbar next to which popups are shown: with two taskbars only one does it
    Q_PROPERTY(QQuickItem *first READ first NOTIFY firstChanged)
    // another window of the taskbar that is open (the sound panel, ...): popups go next to it, not on top of it
    Q_PROPERTY(QRect other READ other NOTIFY otherChanged)
public:
    explicit Notifications(QObject *parent = nullptr);
    // one line for the core: ["dismiss", key]
    Q_INVOKABLE void tell(const QVariantList &what);
    // a button of a message; the app gets the right to come to the front with it
    Q_INVOKABLE void act(QQuickItem *from, const QVariantMap &note, const QString &name);
    // a link or a file, with the app that is set for it
    Q_INVOKABLE void openUrl(QQuickItem *from, const QString &url);
    // System Settings > Notifications, for this app or for all
    Q_INVOKABLE void settings(QQuickItem *from, const QVariantMap &note = {});
    Q_INVOKABLE void adopt(QQuickItem *part);
    QQuickItem *first() const { return m_parts.value(0); }
    QRect other() const { return m_other && m_other->isVisible() ? m_other->geometry() : QRect(); }
    // the windows of the taskbar's model: is the one in front in fullscreen? None: nobody wants to know
    Q_INVOKABLE void track(QAbstractItemModel *windows);
    // a click on a message without an action brings its app to the front, if it has a window
    Q_INVOKABLE bool hasWindow(QAbstractItemModel *windows, const QString &entry) const;
    Q_INVOKABLE void showWindow(QAbstractItemModel *windows, const QString &entry);
Q_SIGNALS:
    void stateChanged();
    void popupsChanged();
    void groupsChanged();
    void firstChanged();
    void noteChanged(const QVariantMap &note);
    void show();
    void otherChanged();

private Q_SLOTS:
    void fullscreen();

private:
    static constexpr int Version = 1; // as in core/src/core.rs
    void link();
    void read();
    void screens();
    void withToken(QQuickItem *from, const QString &app, std::function<void(const QString &)> then);
    QModelIndex window(QAbstractItemModel *windows, const QString &entry) const;
    void osd(const QString &icon, const QString &text);
    QLocalSocket m_line;
    QTimer m_again;
    QVariantMap m_state;
    QVariantList m_popups, m_groups;
    QList<QPointer<QQuickItem>> m_parts;
    QPointer<QAbstractItemModel> m_windows;
    QPointer<QWindow> m_other;
    int m_fullRole = -1, m_tries = 0;
    bool m_ready = false, m_full = false, m_mirrored = false, m_byKey = false, m_renewed = false;
};
