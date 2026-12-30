// SPDX-License-Identifier: GPL-3.0-or-later
#include "sound.h"
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDir>
#include <QFile>
#include <QStandardPaths>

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
        m_state.remove(u"recs"_s); // no program listens to anything now
        setVoice(0, 0);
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
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + u"/floppaos"_s;
    QDir().mkpath(dir);
    m_files.addPath(dir);
    connect(&m_files, &QFileSystemWatcher::directoryChanged, this, &Sound::readMicSign);
    readMicSign();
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
    if (!m_ears.isEmpty()) {
        m_core.write("hear 1\n");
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
        } else if (line.startsWith("mic ")) {
            const QList<QByteArray> w = line.mid(4).trimmed().split(' ');
            setVoice(w.value(0).toInt(), w.value(1).toInt());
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

void Sound::setVoice(int percent, int word)
{
    if (std::exchange(m_voice, percent) != percent) {
        Q_EMIT voiceChanged();
    }
    if (std::exchange(m_voiceWord, word) != word) {
        Q_EMIT voiceWordChanged();
    }
}

void Sound::hear(QObject *who, bool on)
{
    const bool before = !m_ears.isEmpty();
    if (on && !m_ears.contains(who)) {
        m_ears[who] = connect(who, &QObject::destroyed, this, [this, who] { hear(who, false); });
    } else if (!on) {
        disconnect(m_ears.take(who));
    }
    if (before != !m_ears.isEmpty()) {
        tell(before ? u"hear 0"_s : u"hear 1"_s);
        if (before) {
            setVoice(0, 0);
        }
    }
}

void Sound::wideSign(QObject *who)
{
    m_wide.insert(who);
    connect(who, &QObject::destroyed, this, [this, who] {
        m_wide.remove(who);
        Q_EMIT micWideChanged();
    });
    Q_EMIT micWideChanged();
}

void Sound::readMicSign()
{
    QFile f(m_files.directories().value(0) + u"/mic-sign"_s);
    const QString said = f.open(QIODevice::ReadOnly) ? QString::fromLatin1(f.read(16)).trimmed() : QString();
    const QString how = said == u"wide" || said == u"off" ? said : u"small"_s;
    if (std::exchange(m_micSign, how) != how) {
        Q_EMIT micSignChanged();
    }
}

void Sound::setMicSign(const QString &how)
{
    QProcess::startDetached(u"/usr/lib/floppaos/taskbar-look"_s, {u"--set"_s, u"mic"_s, how});
}

void Sound::showMic(int percent)
{
    auto m = QDBusMessage::createMethodCall(u"org.kde.plasmashell"_s, u"/org/kde/osdService"_s, u"org.kde.osdService"_s, u"microphoneVolumeChanged"_s);
    m << percent;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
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
