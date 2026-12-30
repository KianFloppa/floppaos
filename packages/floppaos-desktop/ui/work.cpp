// SPDX-License-Identifier: GPL-3.0-or-later
// The work on files. Rules: nothing is replaced without a question (KIO asks), nothing is deleted for good without a question, and everything else can be undone.
#include "desk.h"
#include <KFileItem>
#include <KFileUtils>
#include <KIO/CopyJob>
#include <KIO/DeleteOrTrashJob>
#include <KIO/FileUndoManager>
#include <KIO/JobUiDelegateFactory>
#include <KIO/MkdirJob>
#include <KIO/OpenUrlJob>
#include <KIO/Paste>
#include <KIO/PasteJob>
#include <KIO/StoredTransferJob>
#include <KPropertiesDialog>
#include <KUrlMimeData>
#include <QClipboard>
#include <QGuiApplication>
#include <QMimeData>
#include <sys/stat.h>

using namespace Qt::StringLiterals;

/// Something has this name, also a link to nothing (QFile::exists says no there)
static bool taken(const QUrl &u)
{
    struct stat s;
    return ::lstat(QFile::encodeName(u.toLocalFile()).constData(), &s) == 0;
}

/// The key of a name, as the core writes it
static QString keyOf(const QString &name) { return QString::fromLatin1(name.toUtf8().toPercentEncoding(" ()+,=@&!$;:")); }

QList<QUrl> Desk::urls() const
{
    QList<QUrl> l;
    for (const Thing &t : m_all) {
        // a name that Qt cannot read is another name for it: the work would be done on a wrong file or on none
        if (t.selected && !t.odd) {
            l << urlOf(t);
        }
    }
    return l;
}

void Desk::look(KJob *job)
{
    connect(job, &KJob::result, this, [this](KJob *j) {
        if (j->error() && j->error() != KIO::ERR_USER_CANCELED && j->error() != KJob::KilledJobError) {
            say(j->errorString());
        }
    });
}

void Desk::open()
{
    const auto l = urls();
    if (l.isEmpty() && chosen()) {
        return say(u"The name of this file cannot be read. Give it another name first."_s);
    }
    for (const QUrl &u : l) {
        // asks before a program or a starter is run that did not come with the system
        auto *job = new KIO::OpenUrlJob(u);
        job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
        job->setShowOpenOrExecuteDialog(true);
        job->setRunExecutables(true);
        job->start();
    }
}

void Desk::openFolder()
{
    if (m_path.isEmpty()) {
        return;
    }
    auto *job = new KIO::OpenUrlJob(folder(), u"inode/directory"_s);
    job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    job->start();
}

void Desk::rename(int n, const QString &name)
{
    const Thing *t = at(n);
    if (!t || name == t->name) {
        return;
    }
    if (name.isEmpty() || name == "."_L1 || name == ".."_L1 || name.contains(u'/') || name.contains(QChar(0))) {
        return say(u"This is no name for a file."_s);
    }
    if (t->odd) {
        return m_core->tell({u"rename"_s, m_view, t->key, name}); // Rust can read every name
    }
    const QUrl from = urlOf(*t), to = QUrl::fromLocalFile(m_path + u'/' + name);
    if (taken(to)) {
        return say(u"There is already a file with the name \"%1\"."_s.arg(name));
    }
    // if somebody else takes the name in this moment KIO asks, it does not replace
    KIO::CopyJob *job = KIO::moveAs(from, to, KIO::HideProgressInfo);
    job->setUiDelegate(KIO::createDefaultJobUiDelegate());
    KIO::FileUndoManager::self()->recordCopyJob(job);
    look(job);
}

QUrl Desk::freeName(const QString &wish) const
{
    QUrl u = QUrl::fromLocalFile(m_path + u'/' + wish);
    return taken(u) ? QUrl::fromLocalFile(m_path + u'/' + KFileUtils::suggestName(folder(), wish)) : u;
}

void Desk::made(const QUrl &url, QPoint cell, bool rename)
{
    const QString k = keyOf(url.fileName());
    if (rename) {
        m_rename = k;
    }
    take({k}, cell);
}

void Desk::newFolder(int col, int row)
{
    if (m_path.isEmpty()) {
        return; // nobody has said yet which folder it is
    }
    const QUrl u = freeName(u"New folder"_s);
    made(u, {col, row}, true);
    auto *job = KIO::mkdir(u);
    KIO::FileUndoManager::self()->recordJob(KIO::FileUndoManager::Mkdir, {}, u, job);
    look(job);
}

void Desk::newFile(int col, int row, const QString &pattern)
{
    if (m_path.isEmpty()) {
        return;
    }
    if (pattern.isEmpty()) {
        const QUrl u = freeName(u"New text file.txt"_s);
        made(u, {col, row}, true);
        // without the flag that replaces: it fails when the name was taken in this moment
        auto *job = KIO::storedPut(QByteArray(), u, -1, KIO::HideProgressInfo);
        KIO::FileUndoManager::self()->recordJob(KIO::FileUndoManager::Put, {}, u, job);
        return look(job);
    }
    const QUrl from = QUrl::fromLocalFile(pattern), u = freeName(from.fileName());
    made(u, {col, row}, true);
    KIO::CopyJob *job = KIO::copyAs(from, u, KIO::HideProgressInfo);
    job->setUiDelegate(KIO::createDefaultJobUiDelegate());
    KIO::FileUndoManager::self()->recordCopyJob(job);
    look(job);
}

static void away(Desk *d, const QList<QUrl> &l, bool forGood)
{
    if (l.isEmpty()) {
        return d->chosen() ? d->say(u"The name of this file cannot be read. Give it another name first."_s) : void();
    }
    using Ask = KIO::AskUserActionInterface;
    // the trash asks only if the user wants that; where there is no trash KIO asks before it deletes. For good: always asks
    auto *job = new KIO::DeleteOrTrashJob(l, forGood ? Ask::Delete : Ask::Trash, forGood ? Ask::ForceConfirmation : Ask::DefaultConfirmation, d);
    QObject::connect(job, &KJob::result, d, [d](KJob *j) {
        if (j->error() && j->error() != KIO::ERR_USER_CANCELED && j->error() != KJob::KilledJobError) {
            d->say(j->errorString());
        }
    });
    job->start();
}
void Desk::trash() { away(this, urls(), false); }
void Desk::erase() { away(this, urls(), true); }

QMimeData *Desk::mime(bool cut) const
{
    auto *m = new QMimeData;
    m->setUrls(urls());
    KUrlMimeData::exportUrlsToPortal(m); // for apps in a sandbox
    KIO::setClipboardDataCut(m, cut);
    return m;
}

void Desk::copy(bool cut)
{
    if (urls().isEmpty()) {
        return;
    }
    QGuiApplication::clipboard()->setMimeData(mime(cut));
    for (int n = 0; n < m_all.size(); ++n) {
        const bool on = cut && m_all[n].selected;
        if (m_all[n].cut != on) {
            m_all[n].cut = on;
            changed(n, {Cut});
        }
    }
    // looked at only while something is cut
    disconnect(m_clipboard);
    if (cut) {
        m_clipboard = connect(QGuiApplication::clipboard(), &QClipboard::dataChanged, this, &Desk::watchClipboard);
    }
}

void Desk::watchClipboard()
{
    const QMimeData *m = QGuiApplication::clipboard()->mimeData();
    if (m && KIO::isClipboardDataCut(m) && QGuiApplication::clipboard()->ownsClipboard()) {
        return;
    }
    disconnect(m_clipboard);
    for (int n = 0; n < m_all.size(); ++n) {
        if (std::exchange(m_all[n].cut, false)) {
            changed(n, {Cut});
        }
    }
}

void Desk::paste(int col, int row)
{
    const QMimeData *m = QGuiApplication::clipboard()->mimeData();
    if (!m || !m_there || m_path.isEmpty()) {
        return;
    }
    KIO::Job *job = KIO::paste(m, folder());
    if (!job) {
        return;
    }
    job->setUiDelegate(KIO::createDefaultJobUiDelegate());
    if (auto *p = qobject_cast<KIO::PasteJob *>(job)) {
        connect(p, &KIO::PasteJob::itemCreated, this, [this, col, row](const QUrl &u) {
            if (u.adjusted(QUrl::RemoveFilename | QUrl::StripTrailingSlash) == folder()) {
                made(u, {col, row}, false);
            }
        });
    }
    look(job);
}

void Desk::undo()
{
    if (KIO::FileUndoManager::self()->isUndoAvailable()) {
        KIO::FileUndoManager::self()->undo();
    }
}

void Desk::properties()
{
    KFileItemList l;
    for (const QUrl &u : chosen() ? urls() : QList<QUrl>{folder()}) {
        l << KFileItem(u);
    }
    if (!l.isEmpty()) {
        KPropertiesDialog::showDialog(l, nullptr, false);
    }
}
