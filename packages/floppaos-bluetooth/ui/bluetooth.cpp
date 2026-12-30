// SPDX-License-Identifier: GPL-3.0-or-later
#include "bluetooth.h"
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDesktopServices>
#include <QJsonArray>
#include <QStandardPaths>
#include <QUrl>

using namespace Qt::StringLiterals;

Bluetooth::Bluetooth(QObject *parent)
    : QObject(parent)
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_BLUETOOTH", u"/usr/lib/floppaos/bluetooth"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Bluetooth::start);
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Bluetooth::read);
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

Bluetooth::~Bluetooth()
{
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Bluetooth::start()
{
    m_core.start();
    if (m_watch) {
        tell({u"open"_s});
    }
}

void Bluetooth::read()
{
    QJsonObject state;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            state = o; // only the newest counts
        } else if (type == "sound"_L1) {
            Q_EMIT sound(o.toVariantMap());
        } else if (type == "note"_L1) {
            note(o["title"_L1].toString(), o["text"_L1].toString());
        } else if (type == "dun"_L1) {
            oldPhone(o["address"_L1].toString(), o["name"_L1].toString());
        }
    }
    if (!state.isEmpty()) {
        m_state = state.toVariantMap();
        m_ready = state["ready"_L1].toBool();
        Q_EMIT stateChanged();
    }
}

void Bluetooth::setWatch(bool on)
{
    if (m_watch == on) {
        return;
    }
    m_watch = on;
    tell({on ? u"open"_s : u"close"_s});
    Q_EMIT watchChanged();
}

void Bluetooth::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

void Bluetooth::settings()
{
    QProcess::startDetached(u"systemsettings"_s, {u"kcm_bluetooth"_s});
}

void Bluetooth::send(const QString &key)
{
    QProcess::startDetached(u"bluedevil-sendfile"_s, {u"-u"_s, key});
}

void Bluetooth::browse(const QString &key)
{
    // ".../dev_AA_BB_CC_DD_EE_FF"
    const QString url = u"obexftp://"_s + key.section("/dev_"_L1, 1).replace(u'_', u'-') + u'/';
    // only KDE's own file manager can look into a phone over Bluetooth
    const QString dolphin = QStandardPaths::findExecutable(u"dolphin"_s);
    if (!dolphin.isEmpty()) {
        QProcess::startDetached(dolphin, {url});
    } else {
        QDesktopServices::openUrl(QUrl(url));
    }
}

void Bluetooth::note(const QString &title, const QString &text)
{
    // the text of a message may hold marks, and the name in it comes from the device
    auto m = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s, u"org.freedesktop.Notifications"_s, u"Notify"_s);
    m << u"Bluetooth"_s << 0u << u"preferences-system-bluetooth"_s << title << text.toHtmlEscaped() << QStringList() << QVariantMap{{u"desktop-entry"_s, u"kcm_bluetooth"_s}} << -1;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}

void Bluetooth::oldPhone(const QString &address, const QString &name)
{
    // it needs the number of the provider: KDE's part for networks asks for that
    auto m = QDBusMessage::createMethodCall(u"org.kde.plasmanetworkmanagement"_s, u"/org/kde/plasmanetworkmanagement"_s, u"org.kde.plasmanetworkmanagement"_s, u"addBluetoothConnection"_s);
    m << address << u"dun"_s << name;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}
