// SPDX-License-Identifier: GPL-2.0-or-later
// The Microphone page: makes the microphone louder than 100 %. PipeWire does the work (wpctl) and remembers it for every microphone.
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <QProcess>
#include <QTimer>
#include <cmath>

class Mic : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(QString name READ name NOTIFY changed)
    // how many decibels louder than 100 %; below 0: turned down
    Q_PROPERTY(qreal boost READ boost WRITE setBoost NOTIFY changed)
    Q_PROPERTY(bool muted READ muted WRITE setMuted NOTIFY changed)
    // the loudest moment just now, 0 to 1
    Q_PROPERTY(qreal level READ level NOTIFY levelChanged)
    Q_PROPERTY(bool listening READ listening WRITE setListening NOTIFY listeningChanged)

public:
    Mic(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        // everything counts at once
        setButtons(NoAdditionalButton);
        connect(&m_listen, &QProcess::readyReadStandardOutput, this, &Mic::heard);
        connect(&m_listen, &QProcess::finished, this, &Mic::listeningChanged);
        m_look.setInterval(2000); // another microphone plugged in, or changed somewhere else
        connect(&m_look, &QTimer::timeout, this, &Mic::look);
        look();
    }
    ~Mic() override
    {
        m_listen.kill();
        m_listen.waitForFinished(500);
    }

    // clang-format off
    QString name() const { return m_name; }
    qreal boost() const { return m_boost; }
    bool muted() const { return m_muted; }
    qreal level() const { return m_level; }
    bool listening() const { return m_listen.state() != QProcess::NotRunning; }
    // clang-format on

    void setBoost(qreal db)
    {
        // wpctl's number is the cube root of the real factor
        run({QStringLiteral("set-volume"), MIC, QString::number(std::pow(10.0, qBound(-40.0, db, 18.0) / 60.0), 'f', 3)});
        look();
    }
    void setMuted(bool on)
    {
        run({QStringLiteral("set-mute"), MIC, on ? QStringLiteral("1") : QStringLiteral("0")});
        look();
    }
    // Only while the page is open. Nothing is saved; the sound goes through this number and is gone
    void setListening(bool on)
    {
        if (on == listening()) {
            return;
        }
        if (on) {
            m_listen.start(QStringLiteral("pw-record"), {QStringLiteral("--rate=16000"), QStringLiteral("--channels=1"), QStringLiteral("--format=s16"), QStringLiteral("--raw"), QStringLiteral("-")});
            m_look.start();
        } else {
            m_look.stop();
            m_listen.kill();
            m_level = 0;
            Q_EMIT levelChanged();
        }
        Q_EMIT listeningChanged();
    }

Q_SIGNALS:
    void changed();
    void levelChanged();
    void listeningChanged();

private:
    static inline const QString MIC = QStringLiteral("@DEFAULT_AUDIO_SOURCE@");

    static QString run(const QStringList &args)
    {
        QProcess p;
        p.start(QStringLiteral("wpctl"), args);
        return p.waitForFinished(2000) && p.exitCode() == 0 ? QString::fromUtf8(p.readAllStandardOutput()) : QString();
    }
    void look()
    {
        const QString about = run({QStringLiteral("inspect"), MIC});
        const auto field = [&](const QString &key) {
            const QString start = key + QStringLiteral(" = \"");
            const int at = about.indexOf(start);
            return at < 0 ? QString() : about.mid(at + start.size()).section(QLatin1Char('"'), 0, 0);
        };
        // without a microphone PipeWire can name a speaker's echo here
        const QString name = field(QStringLiteral("media.class")).startsWith(QLatin1String("Audio/Source")) ? field(QStringLiteral("node.description")) : QString();
        const QString volume = run({QStringLiteral("get-volume"), MIC}); // "Volume: 1.00 [MUTED]"
        const qreal number = volume.section(QLatin1Char(' '), 1, 1).toDouble();
        const qreal boost = number > 0 ? 60 * std::log10(number) : -40;
        const bool muted = volume.contains(QLatin1String("MUTED"));
        if (name != m_name || boost != m_boost || muted != m_muted) {
            m_name = name;
            m_boost = boost;
            m_muted = muted;
            Q_EMIT changed();
        }
    }
    void heard()
    {
        m_rest += m_listen.readAllStandardOutput();
        const int n = m_rest.size() / 2;
        const auto *s = reinterpret_cast<const qint16 *>(m_rest.constData());
        int top = 0;
        for (int i = 0; i < n; ++i) {
            top = qMax(top, qAbs(int(s[i])));
        }
        m_rest = m_rest.right(m_rest.size() % 2);
        // falls slowly, so the eye can follow
        m_level = qMax(top / 32767.0, m_level * 0.86);
        Q_EMIT levelChanged();
    }

    QString m_name;
    qreal m_boost = 0, m_level = 0;
    bool m_muted = false;
    QProcess m_listen;
    QByteArray m_rest;
    QTimer m_look;
};

K_PLUGIN_CLASS_WITH_JSON(Mic, "kcm_floppaos_mic.json")

#include "mic.moc"
