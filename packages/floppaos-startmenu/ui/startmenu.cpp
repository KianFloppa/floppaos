// SPDX-License-Identifier: GPL-3.0-or-later
#include "startmenu.h"
#include <KIO/ApplicationLauncherJob>
#include <KIO/CommandLauncherJob>
#include <KIO/OpenFileManagerWindowJob>
#include <KIO/OpenUrlJob>
#include <KNotificationJobUiDelegate>
#include <KService>
#include <QClipboard>
#include <QDBusConnection>
#include <QDir>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>

using namespace Qt::StringLiterals;

StartCore::StartCore()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_STARTMENU", u"/usr/lib/floppaos/startmenu"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, [this] { m_core.start(); });
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &StartCore::read);
    connect(&m_core, &QProcess::started, this, [this] {
        if (!first.isEmpty()) {
            tell(first);
        }
    });
    const auto ended = [this] {
        // what was seen last stays: the apps in it can still be started
        // it has not said a word five times in a row: KDE's comes back at the next start of the taskbar (desktop-switch looks for this line)
        if (++m_failed == 5) {
            qWarning("floppaos-part-broken: startmenu");
        }
        m_again.start();
    };
    connect(&m_core, &QProcess::finished, this, ended);
    connect(&m_core, &QProcess::errorOccurred, this, [ended](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    m_core.start();
}

StartCore::~StartCore()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void StartCore::read()
{
    QJsonObject now;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        if (o["type"_L1].toString() == "state"_L1) {
            now = o; // only the newest counts
        } else {
            Q_EMIT said(o.toVariantMap());
        }
    }
    if (!now.isEmpty()) {
        m_failed = 0;
        state = now.toVariantMap();
        Q_EMIT changed();
    }
}

void StartCore::tell(const QVariantList &what)
{
    if (what.value(0) == u"set"_s) {
        first = what;
    }
    if (m_core.state() == QProcess::Running) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

// KDE's own loader forgets its drawings with the same message; only after that it is worth asking for them again
void Start::newIcons(int group)
{
    if (group == 0) {
        QTimer::singleShot(200, this, &Start::iconsNew);
    }
}

Start::Start(QObject *parent)
    : QObject(parent)
{
    static std::weak_ptr<StartCore> one;
    m_core = one.lock();
    if (!m_core) {
        m_core = std::make_shared<StartCore>();
        one = m_core;
    }
    connect(m_core.get(), &StartCore::changed, this, &Start::stateChanged);
    connect(m_core.get(), &StartCore::said, this, &Start::said);
    QDBusConnection::sessionBus().connect(QString(), u"/KIconLoader"_s, u"org.kde.KIconLoader"_s, u"iconChanged"_s, this, SLOT(newIcons(int)));
}

void Start::tell(const QVariantList &what)
{
    m_core->tell(what);
}

static void run(KJob *job)
{
    job->setUiDelegate(new KNotificationJobUiDelegate(KJobUiDelegate::AutoErrorHandlingEnabled));
    job->start();
}

void Start::launch(const QVariantMap &what, const QString &action)
{
    const QString kind = what["kind"_L1].toString(), id = what["id"_L1].toString();
    if (kind == "app"_L1) {
        // by the name of its file, or by the file itself when KDE has not read it yet
        KService::Ptr s = KService::serviceByStorageId(id);
        if (!s) {
            s = KService::Ptr(new KService(what["file"_L1].toString()));
        }
        if (!s->isValid()) {
            return;
        }
        if (action.isEmpty()) {
            run(new KIO::ApplicationLauncherJob(s));
        } else {
            for (const auto &a : s->actions()) {
                if (a.name() == action) {
                    run(new KIO::ApplicationLauncherJob(a));
                    break;
                }
            }
        }
        tell({u"used"_s, id});
    } else if (kind == "page"_L1) {
        settings(what["page"_L1].toString());
        tell({u"used"_s, id});
    } else if (kind == "sum"_L1) {
        QGuiApplication::clipboard()->setText(what["text"_L1].toString());
    } else if (kind == "run"_L1) {
        run(new KIO::CommandLauncherJob(u"floppa-terminal"_s, {u"-e"_s, u"bash"_s, u"-c"_s, what["text"_L1].toString() + u"; echo; read -rsn1 -p 'Press a key to close'"_s}));
    } else if (const QUrl url(what["url"_L1].toString()); url.isValid()) {
        auto *job = new KIO::OpenUrlJob(url);
        job->setRunExecutables(false); // a file from the list is opened, never started
        run(job);
    }
}

void Start::show(const QString &file) const
{
    KIO::highlightInFileManager({QUrl::fromLocalFile(file)});
}

void Start::settings(const QString &page) const
{
    auto *job = new KIO::CommandLauncherJob(u"systemsettings"_s, page.isEmpty() ? QStringList() : QStringList{page});
    job->setDesktopName(u"systemsettings"_s);
    run(job);
}

void Start::home() const
{
    run(new KIO::OpenUrlJob(QUrl::fromLocalFile(QDir::homePath())));
}
