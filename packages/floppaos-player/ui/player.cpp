// SPDX-License-Identifier: GPL-3.0-or-later
#include "player.h"
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

using namespace Qt::StringLiterals;

Core::Core()
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_PLAYER", u"/usr/lib/floppaos/player"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Core::start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Core::read);
    const auto ended = [this] {
        state.clear();
        Q_EMIT changed();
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

Core::~Core()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Core::start()
{
    m_core.start();
    if (!m_who.isEmpty()) {
        tell({u"open"_s});
    }
}

void Core::read()
{
    QByteArray line;
    while (m_core.canReadLine()) {
        line = m_core.readLine(); // only the newest counts
    }
    if (const QJsonObject o = QJsonDocument::fromJson(line).object(); o["type"_L1] == "state"_L1) {
        state = o.toVariantMap();
        since.start();
        Q_EMIT changed();
    }
}

void Core::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

void Core::look(QObject *who, bool on)
{
    if (on) {
        m_who.insert(who);
        tell({u"open"_s}); // for everybody new: where in the song it is right now
    } else if (m_who.remove(who) && m_who.isEmpty()) {
        tell({u"close"_s});
    }
}

Player::Player(QObject *parent)
    : QObject(parent)
{
    static std::weak_ptr<Core> one;
    m_core = one.lock();
    if (!m_core) {
        one = m_core = std::make_shared<Core>();
    }
    connect(m_core.get(), &Core::changed, this, &Player::stateChanged);
}

Player::~Player()
{
    m_core->look(this, false);
}

void Player::setWatch(bool on)
{
    if (m_watch != on) {
        m_watch = on;
        m_core->look(this, on);
        Q_EMIT watchChanged();
    }
}

double Player::position(double length, double rate) const
{
    const double at = m_core->state[u"now"_s].toMap()[u"position"_s].toDouble() + (m_core->since.isValid() ? double(m_core->since.elapsed()) * rate : 0);
    return length > 0 ? qMin(at, length) : at;
}
