// SPDX-License-Identifier: GPL-3.0-or-later
#include "files.h"
#include <KApplicationTrader>
#include <KConfigGroup>
#include <KFileItem>
#include <KFileItemActions>
#include <KFileItemListProperties>
#include <KIO/DeleteOrTrashJob>
#include <KIO/OpenFileManagerWindowJob>
#include <KIO/PreviewJob>
#include <KPropertiesDialog>
#include <KProtocolManager>
#include <KSharedConfig>
#include <KUrlMimeData>
#include <QClipboard>
#include <QGuiApplication>
#include <QMenu>
#include <QMimeData>
#include <QMimeDatabase>
#include <QPainter>
#include <QQuickWindow>
#include <QTimer>

using namespace Qt::StringLiterals;

FilePreview::FilePreview(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
}

FilePreview::~FilePreview()
{
    if (m_job) {
        m_job->kill();
    }
}

void FilePreview::setUrl(const QString &url)
{
    if (m_url == url) {
        return;
    }
    m_url = url;
    m_icon = QMimeDatabase().mimeTypeForFile(QUrl(url).path(), QMimeDatabase::MatchExtension).iconName();
    m_image = {};
    Q_EMIT urlChanged();
    Q_EMIT changed();
    // a moment later: an app may still be writing it
    QTimer::singleShot(0, this, &FilePreview::ask);
}

void FilePreview::ask()
{
    if (m_job) {
        m_job->kill();
    }
    const QUrl u(m_url);
    if (!u.isValid() || m_url.isEmpty()) {
        return;
    }
    static const QStringList kinds = KIO::PreviewJob::availablePlugins();
    m_job = KIO::filePreview(KFileItemList{KFileItem(u)}, QSize(512, 512), &kinds);
    m_job->setScaleType(KIO::PreviewJob::Scaled);
    m_job->setIgnoreMaximumSize();
    connect(m_job, &KIO::PreviewJob::generated, this, [this](const KFileItem &, const QImage &i) {
        m_image = i;
        Q_EMIT changed();
        update();
    });
    m_job->start();
}

void FilePreview::paint(QPainter *p)
{
    if (m_image.isNull()) {
        return;
    }
    p->setRenderHint(QPainter::SmoothPixmapTransform);
    const QSizeF s = QSizeF(m_image.size()).scaled(size(), Qt::KeepAspectRatio);
    p->drawImage(QRectF(QPointF((width() - s.width()) / 2, (height() - s.height()) / 2), s), m_image);
}

QString Menus::openWords(const QString &url) const
{
    const auto type = QMimeDatabase().mimeTypeForFile(QUrl(url).path(), QMimeDatabase::MatchExtension);
    const auto app = KApplicationTrader::preferredService(type.name());
    return app ? u"Open with "_s + app->name() : u"Open"_s;
}

void Menus::popup(QMenu *menu, QQuickItem *at, bool below)
{
    menu->setAttribute(Qt::WA_DeleteOnClose);
    menu->setAttribute(Qt::WA_TranslucentBackground);
    connect(menu, &QMenu::aboutToHide, this, [this] {
        m_open = false;
        Q_EMIT openChanged();
    });
    menu->winId();
    menu->windowHandle()->setTransientParent(at->window());
    // Qt believes that the button is still pressed when a menu opens over a window without focus: the next click would be lost
    QTimer::singleShot(0, at, [at] {
        if (at->window() && at->window()->mouseGrabberItem()) {
            at->window()->mouseGrabberItem()->ungrabMouse();
        }
    });
    menu->popup(below ? at->mapToGlobal(QPointF(0, at->height())).toPoint() : QCursor::pos());
    m_open = true;
    Q_EMIT openChanged();
}

void Menus::text(QQuickItem *edit, const QString &link)
{
    if (!edit || !edit->window()) {
        return;
    }
    auto *menu = new QMenu;
    if (!link.isEmpty()) {
        connect(menu->addAction(QIcon::fromTheme(u"edit-copy"_s), u"Copy link address"_s), &QAction::triggered, this, [link] { QGuiApplication::clipboard()->setText(link); });
        menu->addSeparator();
    }
    const QPointer<QQuickItem> e(edit);
    auto *copy = menu->addAction(QIcon::fromTheme(u"edit-copy"_s), u"Copy"_s);
    connect(copy, &QAction::triggered, this, [e] {
        if (!e) {
            return;
        }
        const QString marked = e->property("selectedText").toString();
        QGuiApplication::clipboard()->setText(marked.isEmpty() ? e->property("plain").toString() : marked);
    });
    connect(menu->addAction(QIcon::fromTheme(u"edit-select-all"_s), u"Select all"_s), &QAction::triggered, this, [e] {
        if (e) {
            QMetaObject::invokeMethod(e, "selectAll");
        }
    });
    popup(menu, edit, false);
}

void Menus::file(QQuickItem *at, const QString &address, bool below)
{
    const QUrl url(address);
    if (!at || !at->window() || !url.isValid()) {
        return;
    }
    auto *menu = new QMenu;
    const QPointer<QQuickItem> who(at);
    const KFileItem item(url);
    const KFileItemListProperties can(KFileItemList{item});
    connect(menu, &QMenu::triggered, this, [this, who](QAction *a) { Q_EMIT used(who, a->property("gone").toBool()); });
    if (KProtocolManager::supportsListing(url)) {
        connect(menu->addAction(QIcon::fromTheme(u"folder-open"_s), u"Show in folder"_s), &QAction::triggered, this, [url] { KIO::highlightInFileManager({url}); });
    }
    auto *actions = new KFileItemActions(menu);
    actions->setItemListProperties(can);
    actions->setParentWidget(menu);
    actions->insertOpenWithActionsTo(nullptr, menu, {});
    connect(menu->addAction(QIcon::fromTheme(u"edit-copy"_s), u"Copy"_s), &QAction::triggered, this, [item] {
        auto *d = new QMimeData;
        KUrlMimeData::setUrls({item.url()}, {item.mostLocalUrl()}, d);
        KUrlMimeData::exportUrlsToPortal(d);
        QGuiApplication::clipboard()->setMimeData(d);
    });
    connect(menu->addAction(QIcon::fromTheme(u"edit-copy-path"_s), u"Copy location"_s), &QAction::triggered, this, [item] {
        QGuiApplication::clipboard()->setText(item.localPath().isEmpty() ? item.url().toDisplayString() : item.localPath());
    });
    menu->addSeparator();
    // KDE's own questions before something goes, as set in the file manager
    const auto away = [this, menu, url](const QString &icon, const QString &words, KIO::AskUserActionInterface::DeletionType how) {
        auto *a = menu->addAction(QIcon::fromTheme(icon), words);
        a->setProperty("gone", true);
        connect(a, &QAction::triggered, this, [url, how] { (new KIO::DeleteOrTrashJob({url}, how, KIO::AskUserActionInterface::DefaultConfirmation, nullptr))->start(); });
    };
    const bool trash = can.isLocal() && can.supportsMoving();
    if (trash) {
        away(u"user-trash"_s, u"Move to trash"_s, KIO::AskUserActionInterface::Trash);
    }
    if (can.supportsDeleting() && (!trash || KConfigGroup(KSharedConfig::openConfig(), u"KDE"_s).readEntry("ShowDeleteCommand", false))) {
        away(u"edit-delete"_s, u"Delete"_s, KIO::AskUserActionInterface::Delete);
    }
    menu->addSeparator();
    actions->addActionsTo(menu);
    menu->addSeparator();
    connect(menu->addAction(QIcon::fromTheme(u"document-properties"_s), u"Properties"_s), &QAction::triggered, this, [url] {
        auto *d = new KPropertiesDialog(url);
        d->setAttribute(Qt::WA_DeleteOnClose);
        d->show();
    });
    popup(menu, at, below);
}
