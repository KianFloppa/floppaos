// SPDX-License-Identifier: GPL-3.0-or-later
// Between the pages (QML) and the core (core/src/main.rs, a program of its own): passes lines on, starts it again when it ends.
#pragma once
#include <QFileSystemWatcher>
#include <QHash>
#include <QJsonDocument>
#include <QJsonObject>
#include <QObject>
#include <QProcess>
#include <QSet>
#include <QTimer>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class Sound : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QVariantMap state MEMBER m_state NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap levels MEMBER m_levels NOTIFY levelsChanged)
    Q_PROPERTY(bool ready MEMBER m_ready NOTIFY stateChanged)
    // how loud everything is right now; costs a little, so only while somebody looks
    Q_PROPERTY(bool watch MEMBER m_watch WRITE setWatch NOTIFY watchChanged)
    // the microphone while a program listens to it: 0 to 100, and in words (core/src/voice.rs)
    Q_PROPERTY(int voice MEMBER m_voice NOTIFY voiceChanged)
    Q_PROPERTY(int voiceWord MEMBER m_voiceWord NOTIFY voiceWordChanged)
    // what the sign of the microphone shows: "small", "wide" or "off" (taskbar-look --set mic ...)
    Q_PROPERTY(QString micSign MEMBER m_micSign NOTIFY micSignChanged)
    // is there a wide one next to the tray? Then the one in the tray goes
    Q_PROPERTY(bool micWide READ micWide NOTIFY micWideChanged)
public:
    explicit Sound(QObject *parent = nullptr);
    ~Sound() override;
    void setWatch(bool on);
    // one line for the core
    Q_INVOKABLE void tell(const QString &line);
    // what a key on the keyboard does, with its sound and the bar on the screen: "increase_volume", "mute", "mic_mute"
    Q_INVOKABLE void key(const QString &name);
    Q_INVOKABLE void open(const QString &page);
    // somebody who shows the voice, or no longer does
    Q_INVOKABLE void hear(QObject *who, bool on);
    // a wide sign says that it is there, until it is gone
    Q_INVOKABLE void wideSign(QObject *who);
    Q_INVOKABLE void setMicSign(const QString &how);
    // the bar on the screen with how loud the microphone is
    Q_INVOKABLE void showMic(int percent);
    bool micWide() const { return !m_wide.isEmpty(); }
Q_SIGNALS:
    void stateChanged();
    void levelsChanged();
    void watchChanged();
    void voiceChanged();
    void voiceWordChanged();
    void micSignChanged();
    void micWideChanged();

private:
    void start();
    void read();
    void setVoice(int percent, int word);
    void readMicSign();
    QProcess m_core;
    QTimer m_again;
    QVariantMap m_state, m_levels;
    bool m_ready = false, m_watch = false;
    QHash<QObject *, QMetaObject::Connection> m_ears;
    QSet<QObject *> m_wide;
    int m_voice = 0, m_voiceWord = 0;
    QString m_micSign = QStringLiteral("small");
    QFileSystemWatcher m_files;
};

// One for the whole taskbar: the loudspeaker and the microphone share one program
class TaskbarSound : public Sound
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
public:
    explicit TaskbarSound(QObject *parent = nullptr) : Sound(parent) {}
};
