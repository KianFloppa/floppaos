// SPDX-License-Identifier: GPL-2.0-or-later
// The Microphone page: makes the microphone louder than 100 %. PipeWire does the work (wpctl) and remembers it for every microphone.
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QTimer>
#include <cmath>

class Mic : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(QString name READ name NOTIFY changed)
    // every microphone there is: {id, name}, and the one all apps use now
    Q_PROPERTY(QVariantList all READ all NOTIFY changed)
    Q_PROPERTY(int chosen READ chosen WRITE setChosen NOTIFY changed)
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
        connect(&m_dump, &QProcess::finished, this, &Mic::counted);
        m_look.setInterval(2000); // another microphone plugged in, or changed somewhere else
        connect(&m_look, &QTimer::timeout, this, &Mic::look);
        look();
    }
    ~Mic() override
    {
        m_dump.kill();
        m_dump.waitForFinished(500);
        m_listen.kill();
        m_listen.waitForFinished(500);
    }

    // clang-format off
    QString name() const { return m_name; }
    QVariantList all() const { return m_all; }
    int chosen() const { return m_chosen; }
    qreal boost() const { return m_boost; }
    bool muted() const { return m_muted; }
    qreal level() const { return m_level; }
    bool listening() const { return m_listen.state() != QProcess::NotRunning; }
    // clang-format on

    // PipeWire remembers it, also after a restart, and every app that listens to "Default" goes over at once
    void setChosen(int id)
    {
        run({QStringLiteral("set-default"), QString::number(id)});
        look();
    }
    void setBoost(qreal db)
    {
        // wpctl's number is the cube root of the real factor
        run({QStringLiteral("set-volume"), MIC, QString::number(std::pow(10.0, qBound(-40.0, db, 20.0) / 60.0), 'f', 3)});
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
    void counted()
    {
        QVariantList all;
        const QJsonArray things = QJsonDocument::fromJson(m_dump.readAllStandardOutput()).array();
        for (const QJsonValue &thing : things) {
            const QJsonObject p = thing[QLatin1String("info")][QLatin1String("props")].toObject();
            if (p.value(QLatin1String("media.class")).toString().startsWith(QLatin1String("Audio/Source"))) {
                const QString name = p.value(QLatin1String("node.description")).toString();
                all << QVariantMap{{QStringLiteral("id"), thing[QLatin1String("id")].toInt()}, {QStringLiteral("name"), name.isEmpty() ? p.value(QLatin1String("node.name")).toString() : name}};
            }
        }
        if (all != m_all) {
            m_all = all;
            Q_EMIT changed();
        }
    }
    void look()
    {
        if (m_dump.state() == QProcess::NotRunning) {
            m_dump.start(QStringLiteral("pw-dump"), {QStringLiteral("--no-colors")});
        }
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
        // "id 52, type PipeWire:Interface:Node"
        const int chosen = name.isEmpty() ? -1 : about.section(QLatin1Char(','), 0, 0).section(QLatin1Char(' '), 1, 1).toInt();
        if (chosen != m_chosen || name != m_name || boost != m_boost || muted != m_muted) {
            m_name = name;
            m_chosen = chosen;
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
    QVariantList m_all;
    int m_chosen = -1;
    qreal m_boost = 0, m_level = 0;
    bool m_muted = false;
    QProcess m_listen, m_dump;
    QByteArray m_rest;
    QTimer m_look;
};

K_PLUGIN_CLASS_WITH_JSON(Mic, "kcm_floppaos_mic.json")

#include "mic.moc"
