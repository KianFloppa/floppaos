// SPDX-License-Identifier: GPL-3.0-or-later
// The icons of one screen as a list for QML, and everything that can be done with them. Which files there are and where they lie comes from the core;
// the work on files is done by KIO, which asks before anything is replaced and can undo it.
#pragma once
#include "core.h"
#include <QAbstractListModel>
#include <QImage>
#include <QJsonArray>
#include <QPointer>
#include <QQuickItem>
#include <QUrl>
#include <QtQmlIntegration/qqmlintegration.h>

class KJob;
class QAction;
class QMenu;
class QMimeData;
namespace KIO
{
class PreviewJob;
}

struct Thing {
    QString key, name, title, icon, kind, url;
    bool odd = false, dir = false, link = false, broken = false, selected = false, cut = false;
    qint64 size = 0, time = 0;
    int col = 0, row = 0;
    QImage preview;
    bool asked = false; // for a preview
};

class Desk : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    // Plasma's object for this desktop: its settings are where the places are kept
    Q_PROPERTY(QObject *place MEMBER m_place WRITE setPlace)
    Q_PROPERTY(QVariantMap want READ want WRITE setWant NOTIFY wantChanged)
    Q_PROPERTY(int cols MEMBER m_cols NOTIFY sizeChanged)
    Q_PROPERTY(int rows MEMBER m_rows NOTIFY sizeChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(int chosen READ chosen NOTIFY selectionChanged)
    Q_PROPERTY(bool there MEMBER m_there NOTIFY countChanged)
    Q_PROPERTY(QString wrong MEMBER m_wrong NOTIFY wrongChanged)
public:
    enum Role { Key = Qt::UserRole + 1, Name, Title, Icon, Dir, Link, Broken, Odd, Col, Row, Selected, Cut, Preview, Tip };
    explicit Desk(QObject *parent = nullptr);
    ~Desk() override;
    int rowCount(const QModelIndex &p = {}) const override { return p.isValid() ? 0 : m_all.size(); }
    QVariant data(const QModelIndex &i, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    int count() const { return m_all.size(); }
    int chosen() const;
    bool ready() const { return !m_path.isEmpty() && m_there; }
    int view() const { return m_view; }
    const Thing *at(int n) const { return n >= 0 && n < m_all.size() ? &m_all[n] : nullptr; }
    const QVariantMap &want() const { return m_want; }
    void setWant(const QVariantMap &w);
    void setPlace(QObject *place);
    QUrl folder() const { return QUrl::fromLocalFile(m_path); }
    QUrl urlOf(const Thing &t) const;
    QUrl targetOf(const Thing &t) const;
    QStringList selectedKeys() const;
    void take(const QStringList &keys, QPoint cell);
    void say(const QString &wrong);
    // says what went wrong when it is done
    void look(KJob *job);

    Q_INVOKABLE int indexAt(int col, int row) const;
    Q_INVOKABLE int find(const QString &begin, int from) const;
    Q_INVOKABLE bool isSelected(int n) const { return at(n) && at(n)->selected; }
    // only these; or these too
    Q_INVOKABLE void select(const QList<int> &rows, bool too = false);
    Q_INVOKABLE void toggle(int n);
    Q_INVOKABLE void selectAll();
    Q_INVOKABLE void selectNone() { select({}); }

    Q_INVOKABLE void open();
    Q_INVOKABLE void openFolder();
    Q_INVOKABLE void rename(int n, const QString &name);
    Q_INVOKABLE void newFolder(int col, int row);
    Q_INVOKABLE void newFile(int col, int row, const QString &pattern = {});
    Q_INVOKABLE void trash();
    Q_INVOKABLE void erase();
    Q_INVOKABLE void copy(bool cut);
    Q_INVOKABLE void paste(int col, int row);
    Q_INVOKABLE void undo();
    Q_INVOKABLE void properties();
    Q_INVOKABLE void again();
    // the right click on icons
    Q_INVOKABLE void menu(QQuickItem *from, bool shift);
    // what the right click on the empty desktop has besides Plasma's own
    // as QObject: QML knows a list of those, one of QAction it cannot read
    Q_INVOKABLE QList<QObject *> actions();
    Q_INVOKABLE void beforeMenu(int col, int row);
    Q_INVOKABLE void drag(QQuickItem *from, int col, int row, int cellWidth, int cellHeight, int iconSize);
    Q_INVOKABLE void moveBy(const QStringList &keys, int cols, int rows);
Q_SIGNALS:
    void wantChanged();
    void sizeChanged();
    void countChanged();
    void selectionChanged();
    void wrongChanged();
    void renameWanted(int n);
    // a setting was chosen in a menu
    void setting(const QString &key, const QVariant &value);

private:
    void heard(const QJsonObject &o);
    void items(const QJsonObject &o);
    void begin();
    void send();
    void previews();
    void changed(int n, const QList<int> &roles = {});
    void watchClipboard();
    QUrl freeName(const QString &wish) const;
    void made(const QUrl &url, QPoint cell, bool rename);
    QList<QUrl> urls() const;
    QMimeData *mime(bool cut) const;

    std::shared_ptr<DeskCore> m_core;
    QObject *m_place = nullptr;
    int m_view;
    QVariantMap m_want;
    QList<Thing> m_all;
    int m_cols = 0, m_rows = 0;
    bool m_there = true, m_fresh = true;
    QString m_path, m_wrong, m_rename;
    QPoint m_menuCell;
    QPointer<KIO::PreviewJob> m_preview;
    QList<QObject *> m_actions;
    QMetaObject::Connection m_clipboard;
    QTimer m_send;
};
