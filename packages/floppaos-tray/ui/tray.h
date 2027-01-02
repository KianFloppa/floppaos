// SPDX-License-Identifier: GPL-3.0-or-later
// Between what is seen (QML) and the core (core/, a program of its own): passes lines on, starts it again when it ends, draws the menus of apps.
#pragma once
#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QProcess>
#include <QQuickItem>
#include <QTimer>
#include <QVariantList>
#include <QtQmlIntegration/qqmlintegration.h>
#include <functional>

class QMenu;

class Tray : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantList items MEMBER m_items NOTIFY itemsChanged)
    // what the core has to know: lines that it gets again when it starts anew
    Q_PROPERTY(QVariantList applets MEMBER m_applets WRITE setApplets NOTIFY settingsChanged)
    Q_PROPERTY(QVariantMap wishes MEMBER m_wishes WRITE setWishes NOTIFY settingsChanged)
    // what is behind the arrow is open: nothing moves to another place
    Q_PROPERTY(bool still MEMBER m_still WRITE setStill NOTIFY settingsChanged)
    // on which side of the taskbar there is room
    Q_PROPERTY(int side MEMBER m_side NOTIFY settingsChanged)
public:
    explicit Tray(QObject *parent = nullptr);
    ~Tray() override;
    void setApplets(const QVariantList &l);
    void setWishes(const QVariantMap &w);
    void setStill(bool on);
    // "activate", "second" (the middle button) or "menu"
    Q_INVOKABLE void act(const QString &what, const QString &key, QQuickItem *at, bool inList = false);
    Q_INVOKABLE void scroll(const QString &key, int x, int y);
    // an app that runs without a window
    Q_INVOKABLE void bring(const QString &id);
    Q_INVOKABLE void quit(const QString &id);
    // what to show for {name, file}: a name that the icon theme knows, else the file
    Q_INVOKABLE QString icon(const QVariantMap &i) const;
public Q_SLOTS:
    void newIcons(int group);
Q_SIGNALS:
    void itemsChanged();
    // the icon theme changed: the same names have other drawings now
    void iconsNew();
    void settingsChanged();

private:
    void start();
    void read();
    void tell(const QVariantList &what);
    void withToken(const std::function<void(const QString &)> &then);
    void menu(const QString &key, const QVariantList &entries);
    void fill(QMenu *menu, const QVariantList &entries);
    void shut();
    QProcess m_core;
    QTimer m_again;
    int m_failed = 0;       // starts in a row that came to nothing
    QVariantList m_items, m_applets;
    QVariantMap m_wishes;
    bool m_still = false;
    int m_side = Qt::TopEdge;
    QPointer<QMenu> m_menu;
    QString m_key;          // of the icon whose menu is open or on its way
    QPointer<QQuickItem> m_at;
    bool m_inList = false;
};
