// SPDX-License-Identifier: GPL-3.0-or-later
// The menus and dragging
#include "desk.h"
#include "dropzone.h"
#include <KFileItem>
#include <KFileItemActions>
#include <KFileItemListProperties>
#include <KIO/DeleteOrTrashJob>
#include <KIO/FileUndoManager>
#include <KIO/JobUiDelegateFactory>
#include <KIO/Paste>
#include <KIO/PasteJob>
#include <Plasma/Applet>
#include <QActionGroup>
#include <QClipboard>
#include <QDir>
#include <QDrag>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QMenu>
#include <QMimeData>
#include <QPainter>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QWindow>

using namespace Qt::StringLiterals;

static QIcon sign(const char *name) { return QIcon::fromTheme(QLatin1String(name)); }

void Desk::menu(QQuickItem *from, bool shift)
{
    KFileItemList l;
    bool bin = false, odd = false, one = chosen() == 1;
    const Thing *first = nullptr;
    int row = -1;
    for (int n = 0; n < m_all.size(); ++n) {
        const Thing &t = m_all[n];
        if (t.selected) {
            odd |= t.odd;
            bin |= t.url.startsWith("trash:"_L1);
            first = first ? first : &t;
            row = row < 0 ? n : row;
            if (!t.odd) {
                l << KFileItem(urlOf(t));
            }
        }
    }
    if (!first || !from || !from->window()) {
        return;
    }
    auto *m = new QMenu;
    m->setAttribute(Qt::WA_DeleteOnClose);
    m->setAttribute(Qt::WA_TranslucentBackground);
    if (!l.isEmpty()) {
        QAction *open = m->addAction(sign("document-open"), u"Open"_s, this, &Desk::open);
        m->setDefaultAction(open);
        auto *more = new KFileItemActions(m);
        more->setItemListProperties(KFileItemListProperties(l));
        connect(more, &KFileItemActions::error, this, &Desk::say);
        more->insertOpenWithActionsTo(nullptr, m, {});
        m->addSeparator();
        m->addAction(sign("edit-cut"), u"Cut"_s, this, [this] { copy(true); });
        m->addAction(sign("edit-copy"), u"Copy"_s, this, [this] { copy(false); });
        if (one && first->dir) {
            const QMimeData *c = QGuiApplication::clipboard()->mimeData();
            if (c && c->hasUrls()) {
                m->addAction(sign("edit-paste"), u"Paste into this folder"_s, this, [this, to = urlOf(*first)] {
                    if (const QMimeData *c = QGuiApplication::clipboard()->mimeData()) {
                        KIO::Job *job = KIO::paste(c, to);
                        if (job) {
                            job->setUiDelegate(KIO::createDefaultJobUiDelegate());
                            look(job);
                        }
                    }
                });
            }
        }
        if (one) {
            m->addAction(sign("edit-rename"), u"Rename"_s, this, [this, row, k = first->key] {
                if (at(row) && at(row)->key == k) {
                    Q_EMIT renameWanted(row);
                }
            });
        }
        m->addSeparator();
        if (bin) {
            m->addAction(sign("trash-empty"), u"Empty the trash"_s, this, [this] {
                (new KIO::DeleteOrTrashJob({}, KIO::AskUserActionInterface::EmptyTrash, KIO::AskUserActionInterface::ForceConfirmation, this))->start();
            });
        }
        if (shift) {
            m->addAction(sign("edit-delete"), u"Delete for good"_s, this, &Desk::erase);
        } else {
            m->addAction(sign("user-trash"), u"Move to the trash"_s, this, &Desk::trash);
        }
        m->addSeparator();
        more->addActionsTo(m, KFileItemActions::MenuActionSource::All);
        m->addSeparator();
        m->addAction(sign("document-properties"), u"Properties"_s, this, &Desk::properties);
    } else if (odd && one) {
        m->addAction(sign("edit-rename"), u"Rename"_s, this, [this, row] { Q_EMIT renameWanted(row); });
    }
    if (m->isEmpty()) {
        delete m;
        return;
    }
    // on Wayland a menu needs the window that it belongs to
    m->winId();
    m->windowHandle()->setTransientParent(from->window());
    if (from->window()->mouseGrabberItem()) {
        from->window()->mouseGrabberItem()->ungrabMouse();
    }
    m->popup(QCursor::pos());
}

void Desk::beforeMenu(int col, int row) { m_menuCell = {col, row}; }

QList<QObject *> Desk::actions()
{
    if (!m_actions.isEmpty()) {
        return m_actions;
    }
    const auto add = [this](const char *icon, const QString &text, auto what) {
        auto *a = new QAction(sign(icon), text, this);
        connect(a, &QAction::triggered, this, what);
        m_actions << a;
        return a;
    };
    const auto sub = [this](const char *icon, const QString &text) {
        auto *m = new QMenu;
        connect(this, &QObject::destroyed, m, &QObject::deleteLater);
        auto *a = new QAction(sign(icon), text, this);
        a->setMenu(m);
        m_actions << a;
        return m;
    };
    QMenu *fresh = sub("document-new", u"New"_s);
    connect(fresh, &QMenu::aboutToShow, this, [this, fresh] {
        fresh->clear();
        fresh->addAction(sign("folder-new"), u"Folder"_s, this, [this] { newFolder(m_menuCell.x(), m_menuCell.y()); });
        fresh->addAction(sign("text-plain"), u"Text file"_s, this, [this] { newFile(m_menuCell.x(), m_menuCell.y()); });
        // what the user has in the folder "Templates"
        const QDir d(QStandardPaths::writableLocation(QStandardPaths::TemplatesLocation));
        const auto l = d != QDir::home() ? d.entryInfoList(QDir::Files, QDir::Name | QDir::IgnoreCase) : QFileInfoList();
        if (!l.isEmpty()) {
            fresh->addSeparator();
        }
        for (const QFileInfo &f : l) {
            fresh->addAction(QIcon::fromTheme(KIO::iconNameForUrl(QUrl::fromLocalFile(f.filePath()))), QString(f.completeBaseName()).replace(u'&', u"&&"_s), this, [this, p = f.filePath()] { newFile(m_menuCell.x(), m_menuCell.y(), p); });
        }
    });
    auto *paste_ = add("edit-paste", u"Paste"_s, [this] { paste(m_menuCell.x(), m_menuCell.y()); });
    auto *undo_ = add("edit-undo", u"Undo"_s, [this] { undo(); });
    QMenu *sort = sub("view-sort", u"Sort by"_s);
    auto *g = new QActionGroup(sort);
    const QStringList orders{u"As I put them"_s, u"Name"_s, u"Size"_s, u"Type"_s, u"Date"_s};
    for (int n = 0; n < orders.size(); ++n) {
        QAction *a = sort->addAction(orders[n], this, [this, n] { Q_EMIT setting(u"sortMode"_s, n); });
        a->setCheckable(true);
        a->setData(n);
        g->addAction(a);
    }
    sort->addSeparator();
    QAction *down = sort->addAction(u"The other way round"_s, this, [this](bool on) { Q_EMIT setting(u"sortDesc"_s, on); });
    down->setCheckable(true);
    QAction *dirs = sort->addAction(u"Folders first"_s, this, [this](bool on) { Q_EMIT setting(u"sortDirsFirst"_s, on); });
    dirs->setCheckable(true);
    QMenu *look = sub("view-list-icons", u"Icons"_s);
    auto *s = new QActionGroup(look);
    const QStringList sizes{u"Tiny"_s, u"Very small"_s, u"Small"_s, u"Medium"_s, u"Large"_s, u"Very large"_s, u"Huge"_s};
    for (int n = 0; n < sizes.size(); ++n) {
        QAction *a = look->addAction(sizes[n], this, [this, n] { Q_EMIT setting(u"iconSize"_s, n); });
        a->setCheckable(true);
        a->setData(n);
        s->addAction(a);
    }
    look->addSeparator();
    QAction *lock = look->addAction(u"Lock their places"_s, this, [this](bool on) { Q_EMIT setting(u"locked"_s, on); });
    lock->setCheckable(true);
    QAction *pictures = look->addAction(u"Small pictures of files"_s, this, [this](bool on) { Q_EMIT setting(u"previews"_s, on); });
    pictures->setCheckable(true);
    look->addAction(u"Select all"_s, this, &Desk::selectAll);
    look->addAction(u"Look again"_s, this, &Desk::again);
    add("folder-open", u"Open the desktop folder"_s, [this] { openFolder(); });
    auto *line = new QAction(this);
    line->setSeparator(true);
    m_actions << line;
    // how it is right now, each time the menu comes
    if (auto a = qobject_cast<Plasma::Applet *>(m_place)) {
        connect(a, &Plasma::Applet::contextualActionsAboutToShow, this, [=, this] {
            select({});
            bool can = false;
            const QMimeData *c = QGuiApplication::clipboard()->mimeData();
            const QString t = KIO::pasteActionText(c, &can, KFileItem(folder()));
            paste_->setEnabled(can && m_there);
            paste_->setText(t.isEmpty() ? u"Paste"_s : t);
            auto *u = KIO::FileUndoManager::self();
            undo_->setEnabled(u->isUndoAvailable());
            undo_->setText(u->isUndoAvailable() ? u->undoText() : u"Undo"_s);
            const auto now = [this](const char *k) { return m_want.value(QLatin1String(k)); };
            for (QAction *a : g->actions()) {
                a->setChecked(a->data().toInt() == now("sort").toInt());
            }
            for (QAction *a : s->actions()) {
                a->setChecked(a->data().toInt() == now("sizeStep").toInt());
            }
            down->setChecked(now("desc").toBool());
            dirs->setChecked(now("dirsFirst").toBool());
            lock->setChecked(now("locked").toBool());
            pictures->setChecked(now("previews").toBool());
        });
    }
    return m_actions;
}

void Desk::drag(QQuickItem *from, int col, int row, int cellWidth, int cellHeight, int iconSize)
{
    if (!from || !from->window() || urls().isEmpty()) {
        return;
    }
    // the icons as they lie, those that are near
    QPixmap p(QSize(cellWidth * 5, cellHeight * 5) * from->window()->devicePixelRatio());
    p.setDevicePixelRatio(from->window()->devicePixelRatio());
    p.fill(Qt::transparent);
    {
        QPainter q(&p);
        q.setOpacity(0.75);
        for (const Thing &t : std::as_const(m_all)) {
            const int x = t.col - col + 2, y = t.row - row + 2;
            if (t.selected && x >= 0 && x < 5 && y >= 0 && y < 5) {
                const QRect r(x * cellWidth + (cellWidth - iconSize) / 2, y * cellHeight + 4, iconSize, iconSize);
                if (t.preview.isNull()) {
                    (t.icon.startsWith(u'/') ? QIcon(t.icon) : QIcon::fromTheme(t.icon, QIcon::fromTheme(u"unknown"_s))).paint(&q, r);
                } else {
                    const QSize s = t.preview.size().scaled(r.size(), Qt::KeepAspectRatio);
                    q.drawImage(QRect(r.center() - QPoint(s.width(), s.height()) / 2, s), t.preview);
                }
            }
        }
    }
    QMimeData *m = mime(false);
    m->setData(DropZone::ours, QJsonDocument(QJsonObject{{u"pid"_s, QCoreApplication::applicationPid()}, {u"view"_s, m_view}, {u"path"_s, m_path}, {u"col"_s, col}, {u"row"_s, row}, {u"keys"_s, QJsonArray::fromStringList(selectedKeys())}}).toJson(QJsonDocument::Compact));
    auto *d = new QDrag(from);
    d->setMimeData(m);
    d->setPixmap(p);
    d->setHotSpot(QPoint(cellWidth * 5 / 2, cellHeight * 2 + 4 + iconSize / 2));
    // the other side does the work, also when it moves: here nothing is ever deleted after a drag
    d->exec(Qt::MoveAction | Qt::CopyAction | Qt::LinkAction, Qt::MoveAction);
}
