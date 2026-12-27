// SPDX-License-Identifier: GPL-3.0-or-later
#include "sound.h"
#include <QDBusConnection>
#include <QDBusMessage>

using namespace Qt::StringLiterals;

Sound::Sound(QObject *parent)
    : QObject(parent)
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_SOUND", u"/usr/lib/floppaos/sound"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Sound::start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Sound::read);
    // the sound system was restarted (an update, a new name for a device): the core ends with it
    const auto ended = [this] {
        m_ready = false;
        m_levels.clear();
        Q_EMIT stateChanged();
        Q_EMIT levelsChanged();
        m_again.start();
    };
    connect(&m_core, &QProcess::finished, this, ended);
    connect(&m_core, &QProcess::errorOccurred, this, [this, ended](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart) {
            ended();
        }
    });
    start();
}

Sound::~Sound()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Sound::start()
{
    m_core.start();
    if (m_watch) {
        m_core.write("watch 1\n");
    }
}

void Sound::read()
{
    QByteArray state, levels;
    while (m_core.canReadLine()) {
        const QByteArray line = m_core.readLine();
        // only the newest of each counts
        if (line.startsWith("state ")) {
            state = line.mid(6);
        } else if (line.startsWith("levels ")) {
            levels = line.mid(7);
        }
    }
    if (!state.isEmpty()) {
        m_state = QJsonDocument::fromJson(state).object().toVariantMap();
        m_ready = !m_state.isEmpty();
        Q_EMIT stateChanged();
    }
    if (!levels.isEmpty()) {
        m_levels = QJsonDocument::fromJson(levels).object().toVariantMap();
        Q_EMIT levelsChanged();
    }
}

void Sound::setWatch(bool on)
{
    if (m_watch == on) {
        return;
    }
    m_watch = on;
    tell(on ? u"watch 1"_s : u"watch 0"_s);
    if (!on) {
        m_levels.clear();
        Q_EMIT levelsChanged();
    }
    Q_EMIT watchChanged();
}

void Sound::tell(const QString &line)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QString(line).replace(u'\n', u' ').toUtf8() + '\n');
    }
}

void Sound::key(const QString &name)
{
    auto m = QDBusMessage::createMethodCall(u"org.kde.kglobalaccel"_s, u"/component/kmix"_s, u"org.kde.kglobalaccel.Component"_s, u"invokeShortcut"_s);
    m << name;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}

void Sound::open(const QString &page)
{
    QProcess::startDetached(u"systemsettings"_s, {page});
}
