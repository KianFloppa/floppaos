// SPDX-License-Identifier: GPL-3.0-or-later
#include "drives.h"
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDesktopServices>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>

using namespace Qt::StringLiterals;

Drives::Drives(QObject *parent)
    : QObject(parent)
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_DRIVES", u"/usr/lib/floppaos/drives"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Drives::start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Drives::read);
    const auto ended = [this] {
        m_state.clear();
        Q_EMIT stateChanged();
        // it has not said a word five times in a row: KDE's comes back at the next start of the taskbar (desktop-switch looks for this line)
        if (++m_failed == 5) {
            qWarning("floppaos-part-broken: drives");
        }
        m_again.start();
    };
    connect(&m_core, &QProcess::finished, this, ended);
    connect(&m_core, &QProcess::errorOccurred, this, [ended](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    start();
}

Drives::~Drives()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Drives::start()
{
    m_core.start();
    tell({u"set"_s, QVariantMap{{u"which"_s, m_which}}});
    if (m_watch) {
        tell({u"open"_s});
    }
}

void Drives::read()
{
    QJsonObject state;
    QStringList fresh;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            state = o; // only the newest counts
        } else if (type == "new"_L1) {
            fresh << o["key"_L1].toString();
        } else if (type == "open"_L1) {
            // Floppa Files, or whatever was chosen for folders
            QDesktopServices::openUrl(QUrl::fromLocalFile(o["path"_L1].toString()));
            Q_EMIT opened();
        } else if (type == "note"_L1) {
            // the name in it comes from the drive
            auto m = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s, u"org.freedesktop.Notifications"_s, u"Notify"_s);
            m << u"Drives"_s << 0u << (o["bad"_L1].toBool() ? u"dialog-warning"_s : u"media-eject"_s) << o["title"_L1].toString() << o["text"_L1].toString().toHtmlEscaped() << QStringList() << QVariantMap() << -1;
            QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
        }
    }
    if (!state.isEmpty()) {
        m_failed = 0;
        m_state = state.toVariantMap();
        Q_EMIT stateChanged();
    }
    for (const QString &key : std::as_const(fresh)) {
        Q_EMIT plugged(key);
    }
}

void Drives::setWatch(bool on)
{
    if (m_watch != on) {
        m_watch = on;
        tell({on ? u"open"_s : u"close"_s});
        Q_EMIT watchChanged();
    }
}

void Drives::setWhich(const QString &which)
{
    if (m_which != which) {
        m_which = which;
        tell({u"set"_s, QVariantMap{{u"which"_s, which}}});
        Q_EMIT watchChanged();
    }
}

void Drives::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}
