// SPDX-License-Identifier: GPL-3.0-or-later
// The apps of one taskbar as a list for QML: picks what belongs on this one from the state of the core, groups, sorts, and changes only the rows
// that are different. And what a click does: windows go to the core, apps are started here (KIO).
#pragma once
#include "core.h"
#include <KService>
#include <QAbstractListModel>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QUrl>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

using namespace Qt::StringLiterals;

class Tasks : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    // the list "launchers" of the settings, as it is written there
    Q_PROPERTY(QStringList launchers READ launchers WRITE setLaunchers NOTIFY launchersChanged)
    Q_PROPERTY(QString screenName READ screenName NOTIFY screenNameChanged)
    Q_PROPERTY(bool onlyScreen MEMBER m_onlyScreen NOTIFY rulesChanged)
    Q_PROPERTY(bool onlyDesktop MEMBER m_onlyDesktop NOTIFY rulesChanged)
    Q_PROPERTY(bool onlyMinimized MEMBER m_onlyMinimized NOTIFY rulesChanged)
    Q_PROPERTY(bool group MEMBER m_group NOTIFY rulesChanged)
    Q_PROPERTY(QStringList apart MEMBER m_apart NOTIFY rulesChanged) // apps that are never grouped
    Q_PROPERTY(int room MEMBER m_room NOTIFY rulesChanged) // windows of an app stay apart while so many fit, 0: always together
    Q_PROPERTY(int sorting MEMBER m_sorting NOTIFY rulesChanged) // 2 name, 3 desktop, everything else: as the user puts them
    Q_PROPERTY(bool toFront MEMBER m_toFront NOTIFY rulesChanged) // pinned apps that do not run stand left of all others
    Q_PROPERTY(bool movable READ movable NOTIFY rulesChanged) // the user decides about the order
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY stateChanged)
    Q_PROPERTY(bool broken READ broken NOTIFY stateChanged)
    Q_PROPERTY(bool still READ still NOTIFY stateChanged) // a window is full screen: nothing moves
    Q_PROPERTY(bool attention READ attention NOTIFY stateChanged)
    Q_PROPERTY(QVariantList desktops READ desktops NOTIFY stateChanged)
    Q_PROPERTY(QString desktop READ desktop NOTIFY stateChanged)
    Q_PROPERTY(QVariantList screens READ screens NOTIFY stateChanged)
public:
    enum Role { Key = Qt::UserRole, App, Name, Icon, Pinned, Windows, Open, Active, Minimized, Attention, Badge, Progress, Sound, Title, Starting };
    explicit Tasks(QObject *parent = nullptr);
    ~Tasks() override;
    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QStringList launchers() const { return m_launchers; }
    void setLaunchers(const QStringList &list);
    QString screenName() const { return m_screen; }
    bool movable() const { return m_sorting != 2 && m_sorting != 3; }
    int count() const { return int(m_rows.size()); }
    bool ready() const { return m_core->ready; }
    bool broken() const { return m_core->broken; }
    bool still() const { return m_still; }
    bool attention() const { return m_attention; }
    QVariantList desktops() const { return m_core->state["desktops"_L1].toArray().toVariantList(); }
    QString desktop() const { return desktopOf(m_screen); }
    QVariantList screens() const { return m_core->state["screens"_L1].toArray().toVariantList(); }
    void key(int number);

    // the item that shows this taskbar: its window tells the monitor and is what the minimize animation goes to
    Q_INVOKABLE void showIn(QQuickItem *item);
    Q_INVOKABLE QVariantMap at(int row) const;
    Q_INVOKABLE void tell(const QVariantList &what) const;
    // to every window of a row
    Q_INVOKABLE void tellAll(int row, const QString &what, const QVariantList &more = {}) const;
    Q_INVOKABLE void launch(int row, const QList<QUrl> &files = {});
    Q_INVOKABLE void action(int row, const QString &id);
    // the window that was used last, or with "next" the one after it
    Q_INVOKABLE QString window(int row, bool next = false) const;
    // the next window of the row (or of all with -1) in this direction, for the wheel
    Q_INVOKABLE void step(int row, int by, bool skipMinimized);
    Q_INVOKABLE void pin(int row, bool on);
    Q_INVOKABLE bool pinUrls(const QList<QUrl> &urls, int before); // false: not only apps
    Q_INVOKABLE bool pinned(const QUrl &url) const;
    Q_INVOKABLE void unpinUrl(const QUrl &url);
    // One is dragged: hold, move as often as needed, then moved (dropped) or unmoved (not wanted after all). Meanwhile no app comes, goes or
    // changes its place, only what is on the icons
    Q_INVOKABLE void hold();
    Q_INVOKABLE bool holdOn(); // the tile has lost the mouse. True: the button is still down, and the hand... signals say what happens
    Q_INVOKABLE void move(int from, int to);
    Q_INVOKABLE void moved();
    Q_INVOKABLE void unmoved();
    Q_INVOKABLE void place(int row, QQuickItem *item);
    Q_INVOKABLE void highlight(const QStringList &windows) const;
    Q_INVOKABLE bool showWindows(int row) const; // all of them side by side (KWin)
    Q_INVOKABLE QUrl file(int row) const; // the .desktop file, for dragging it somewhere
    Q_INVOKABLE void settings() const;
    // the menu of the whole taskbar: our page of the settings, and no window of KDE that can take the taskbar apart
    Q_INVOKABLE void ownMenu(QObject *configure, QObject *add, const QList<QObject *> &others) const;
    Q_INVOKABLE void useOld() const; // KDE's taskbar, when the core does not start

Q_SIGNALS:
    void launchersChanged();
    void launchersEdited(const QStringList &list); // the user did it here: goes into the settings
    void screenNameChanged();
    void rulesChanged();
    void countChanged();
    void stateChanged();
    void pressed(int row); // Meta and a number
    void iconsNew(); // other drawings under the same names (Icon colors in System Settings, another icon pack)
    void handMoved(QPointF at); // in the window
    void handOpened();
    void handShaken(); // another button: not wanted after all

protected:
    bool eventFilter(QObject *o, QEvent *e) override;

private Q_SLOTS:
    void newIcons(int group);

private:
    struct Row {
        QString key, app;
        QString spot; // what it is called in m_order: the app, or the window when the windows of an app stand apart
        QJsonObject about; // without the windows
        QJsonArray windows;
        bool starting = false;
        bool operator==(const Row &) const = default;
    };
    void build();
    void settle(const QList<Row> &rows, const QStringList &pinned, const QSet<QString> &known);
    void look();
    void letGo();
    // each monitor can show another desktop
    QString desktopOf(const QString &screen) const;
    // the app of this row is meant by this pin
    static bool same(const QString &launcher, const Row &row);
    static QString idOf(const QString &launcher);
    static QString launcherOf(const QString &id);
    static KService::Ptr serviceOf(const Row &row);
    void edit(const QStringList &list);
    std::shared_ptr<Core> m_core;
    QList<Row> m_rows;
    // The one place that knows the order of this taskbar, complete: every app, also those whose windows are on another desktop now. The pins are
    // in it as the settings have them; of the others the settings know nothing
    struct Spot {
        QString name, app;
    };
    QList<Spot> m_order;
    QStringList m_launchers, m_pins, m_apart;
    QString m_screen;
    QPointer<QQuickItem> m_item;
    QPointer<QQuickWindow> m_grip; // the window of the taskbar while a tile is in somebody's hand
    bool m_loose = false; // ... and the tile does not get the mouse any more
    QTimer m_later;
    bool m_first = true, m_onlyScreen = false, m_onlyDesktop = true, m_onlyMinimized = false, m_group = true, m_toFront = false, m_still = false, m_attention = false, m_held = false, m_moved = false;
    int m_room = 0, m_sorting = 1;
};
