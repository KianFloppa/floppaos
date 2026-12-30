// SPDX-License-Identifier: GPL-3.0-or-later
#include "clipboard.h"
#include <KGlobalAccel>
#include <QAction>
#include <QIcon>
#include <functional>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

using namespace Qt::StringLiterals;

ClipboardCore::ClipboardCore()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_CLIPBOARD", u"/usr/lib/floppaos/clipboard"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, [this] { m_core.start(); });
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &ClipboardCore::read);
    const auto ended = [this] {
        state.clear();
        Q_EMIT changed();
        // it has not said a word five times in a row: KDE's comes back at the next start of the taskbar (desktop-switch looks for this line)
        if (++m_failed == 5) {
            qWarning("floppaos-part-broken: clipboard");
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

ClipboardCore::~ClipboardCore()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void ClipboardCore::read()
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

void ClipboardCore::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

Clipboard::Clipboard(QObject *parent)
    : QObject(parent)
{
    static std::weak_ptr<ClipboardCore> one;
    m_core = one.lock();
    if (!m_core) {
        m_core = std::make_shared<ClipboardCore>();
        one = m_core;
    }
    connect(m_core.get(), &ClipboardCore::changed, this, &Clipboard::stateChanged);
    connect(m_core.get(), &ClipboardCore::said, this, &Clipboard::said);
}

void Clipboard::tell(const QVariantList &what)
{
    m_core->tell(what);
}

void Clipboard::listen()
{
    if (m_listens) {
        return;
    }
    m_listens = true;
    // under the names of KDE's clipboard: a key that somebody chose there stays
    const auto key = [this](const QString &name, const QString &words, const QKeySequence &keys, const std::function<void()> &does) {
        auto *a = new QAction(QIcon::fromTheme(u"edit-paste"_s), words, this);
        a->setObjectName(name);
        a->setProperty("componentName", u"plasmashell"_s);
        a->setAutoRepeat(false);
        KGlobalAccel::setGlobalShortcut(a, keys);
        connect(a, &QAction::triggered, this, does);
    };
    key(u"show-on-mouse-pos"_s, u"Show what was copied"_s, QKeySequence(Qt::META | Qt::Key_V), [this] { Q_EMIT asked(); });
    key(u"clear-history"_s, u"Clear what was copied"_s, {}, [this] { tell({u"clear"_s}); });
    key(u"cycleNextAction"_s, u"Older one of what was copied"_s, {}, [this] { tell({u"step"_s, 1}); });
    key(u"cyclePrevAction"_s, u"Newer one of what was copied"_s, {}, [this] { tell({u"step"_s, -1}); });
}
