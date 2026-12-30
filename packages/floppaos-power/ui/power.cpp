// SPDX-License-Identifier: GPL-3.0-or-later
#include "power.h"
#include <QDBusConnection>
#include <QDBusMessage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

using namespace Qt::StringLiterals;

PowerCore::PowerCore()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_POWER", u"/usr/lib/floppaos/power"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    const auto start = [this] {
        m_core.start();
        if (awake) {
            tell({u"awake"_s, true});
        }
    };
    connect(&m_again, &QTimer::timeout, this, start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &PowerCore::read);
    const auto ended = [this] {
        state.clear();
        Q_EMIT changed();
        // one that has said something was a good one: a crash after days counts from the beginning
        if (++m_failed < 5) {
            m_again.start();
        } else {
            broken = true;
            Q_EMIT gaveUp();
        }
    };
    connect(&m_core, &QProcess::finished, this, ended);
    connect(&m_core, &QProcess::errorOccurred, this, [ended](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    start();
}

PowerCore::~PowerCore()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void PowerCore::read()
{
    QJsonObject newest;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            newest = o; // only the newest counts
        } else if (type == "note"_L1) {
            note(o["title"_L1].toString(), o["text"_L1].toString());
        }
    }
    if (!newest.isEmpty()) {
        m_failed = 0;
        state = newest.toVariantMap();
        Q_EMIT changed();
    }
}

void PowerCore::tell(const QVariantList &what)
{
    if (what.value(0) == u"awake"_s) {
        awake = what.value(1).toBool();
    }
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

void PowerCore::note(const QString &title, const QString &text)
{
    auto m = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s, u"org.freedesktop.Notifications"_s, u"Notify"_s);
    // the name of a device is in it, and the text of a message may hold marks
    m << u"Battery"_s << 0u << u"battery-low"_s << title << text.toHtmlEscaped() << QStringList() << QVariantMap{{u"desktop-entry"_s, u"kcm_floppaos_power"_s}} << -1;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}

Power::Power(QObject *parent)
    : QObject(parent)
{
    static std::weak_ptr<PowerCore> shared;
    m_core = shared.lock();
    if (!m_core) {
        m_core = std::make_shared<PowerCore>();
        shared = m_core;
    }
    connect(m_core.get(), &PowerCore::changed, this, &Power::stateChanged);
    connect(m_core.get(), &PowerCore::gaveUp, this, &Power::sayBroken);
}

void Power::setPart(const QString &part)
{
    m_part = part;
    if (m_core->broken) {
        sayBroken();
    }
}

void Power::sayBroken()
{
    if (!m_part.isEmpty()) {
        qWarning("floppaos-part-broken: %s", qPrintable(m_part));
    }
}

void Power::settings(const QString &page)
{
    QProcess::startDetached(u"systemsettings"_s, {page});
}
