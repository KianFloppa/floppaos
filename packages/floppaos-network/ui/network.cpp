// SPDX-License-Identifier: GPL-3.0-or-later
#include "network.h"
#include <QDesktopServices>
#include <QJsonArray>
#include <QUrl>

using namespace Qt::StringLiterals;

Network::Network(QObject *parent)
    : QObject(parent)
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_NETWORK", u"/usr/lib/floppaos/network"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Network::start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Network::read);
    const auto ended = [this] {
        m_ready = false;
        m_state.clear();
        Q_EMIT stateChanged();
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

Network::~Network()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Network::start()
{
    m_core.start();
    if (m_watch) {
        tell({u"open"_s});
    }
}

void Network::read()
{
    QJsonObject state;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            state = o; // only the newest counts
            continue;
        }
        if (type == "speed"_L1) {
            Q_EMIT speed(o["device"_L1].toString(), o["down"_L1].toDouble(), o["up"_L1].toDouble());
        } else if (type == "share"_L1) {
            Q_EMIT share(o.toVariantMap());
        } else if (type == "password"_L1) {
            Q_EMIT password(o["key"_L1].toString());
        } else if (type == "settings"_L1) {
            special();
        }
    }
    if (!state.isEmpty()) {
        m_state = state.toVariantMap();
        m_ready = state["ready"_L1].toBool();
        Q_EMIT stateChanged();
    }
}

void Network::setWatch(bool on)
{
    if (m_watch == on) {
        return;
    }
    m_watch = on;
    tell({on ? u"open"_s : u"close"_s});
    Q_EMIT watchChanged();
}

void Network::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

void Network::settings()
{
    QProcess::startDetached(u"systemsettings"_s, {u"kcm_floppaos_internet"_s});
}

void Network::special()
{
    QProcess::startDetached(u"kcmshell6"_s, {u"kcm_networkmanagement"_s});
}

void Network::signIn()
{
    QDesktopServices::openUrl(QUrl(u"http://ping.archlinux.org/"_s));
}
