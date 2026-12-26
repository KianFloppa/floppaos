// SPDX-License-Identifier: GPL-2.0-or-later
// The Game Mode page. The tool /usr/lib/floppaos/gamemode looks at the PC and changes things; this asks it and shows the answer.
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QTimer>

class GameMode : public KQuickConfigModule
{
    Q_OBJECT
    // the tool's answer to "page"
    Q_PROPERTY(QVariantMap facts READ facts NOTIFY changed)
    // [{name, now, best}]: Hz
    Q_PROPERTY(QVariantList screens READ screens NOTIFY changed)
    Q_PROPERTY(bool working READ working NOTIFY changed)
    Q_PROPERTY(QString note READ note NOTIFY changed)

public:
    GameMode(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        setButtons(NoAdditionalButton);
        connect(&m_ask, &QProcess::finished, this, [this] {
            const QVariantMap now = QJsonDocument::fromJson(m_ask.readAllStandardOutput()).object().toVariantMap();
            if (!now.isEmpty() && now != m_facts) {
                m_facts = now;
                Q_EMIT changed();
            }
        });
        connect(&m_kscreen, &QProcess::finished, this, &GameMode::readScreens);
        connect(&m_work, &QProcess::finished, this, &GameMode::done);
        connect(&m_work, &QProcess::errorOccurred, this, [this](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart) {
                done(1);
            }
        });
        m_look.setInterval(2000);
        connect(&m_look, &QTimer::timeout, this, &GameMode::ask);
        m_look.start();
        ask();
        m_kscreen.start(QStringLiteral("kscreen-doctor"), {QStringLiteral("-j")});
    }

    // clang-format off
    QVariantMap facts() const { return m_facts; }
    QVariantList screens() const { return m_screens; }
    bool working() const { return m_work.state() != QProcess::NotRunning; }
    QString note() const { return m_note; }
    // clang-format on

    // "on", "off", "tune power", "tune off", "tune back", "tune more", "tune full", "tune memory"
    Q_INVOKABLE void act(const QString &what)
    {
        if (working()) {
            return;
        }
        m_asked = what;
        const bool image = what == QLatin1String("tune power") || what == QLatin1String("tune off");
        m_note = image ? QStringLiteral("Working. This can take a minute.") : QString();
        m_work.start(QStringLiteral("pkexec"), QStringList{QStringLiteral("/usr/lib/floppaos/gamemode")} + what.split(QLatin1Char(' ')));
        Q_EMIT changed();
    }

Q_SIGNALS:
    void changed();

private:
    void ask()
    {
        if (!working() && m_ask.state() == QProcess::NotRunning) {
            m_ask.start(QStringLiteral("/usr/lib/floppaos/gamemode"), {QStringLiteral("page")});
        }
    }
    void readScreens()
    {
        const QJsonArray outputs = QJsonDocument::fromJson(m_kscreen.readAllStandardOutput()).object().value(QLatin1String("outputs")).toArray();
        for (const QJsonValue &o : outputs) {
            const QJsonArray modes = o[QLatin1String("modes")].toArray();
            QJsonValue now;
            for (const QJsonValue &m : modes) {
                if (m[QLatin1String("id")] == o[QLatin1String("currentModeId")]) {
                    now = m;
                }
            }
            if (!o[QLatin1String("enabled")].toBool() || !now.isObject()) {
                continue;
            }
            double best = 0;
            for (const QJsonValue &m : modes) {
                if (m[QLatin1String("size")] == now[QLatin1String("size")]) {
                    best = qMax(best, m[QLatin1String("refreshRate")].toDouble());
                }
            }
            m_screens << QVariantMap{{QStringLiteral("name"), o[QLatin1String("name")].toString()},
                                     {QStringLiteral("now"), now[QLatin1String("refreshRate")].toDouble()},
                                     {QStringLiteral("best"), best}};
        }
        Q_EMIT changed();
    }
    void done(int code)
    {
        // 126: the password window was closed
        m_note = code == 0 ? (m_asked.startsWith(QLatin1String("tune")) ? QStringLiteral("Counts from the next game on.") : QString())
            : code == 126 ? QString() : QStringLiteral("That could not be switched.");
        // the process counts as running until this function is over; the service looks every 4 seconds
        for (const int wait : {0, 400, 4500}) {
            QTimer::singleShot(wait, this, [this] {
                Q_EMIT changed();
                ask();
            });
        }
    }

    QVariantMap m_facts;
    QVariantList m_screens;
    QString m_note, m_asked;
    QProcess m_ask, m_kscreen, m_work;
    QTimer m_look;
};

K_PLUGIN_CLASS_WITH_JSON(GameMode, "kcm_floppaos_gamemode.json")

#include "gamemode.moc"
