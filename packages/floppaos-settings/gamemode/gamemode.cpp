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
    // what was clicked and is not done yet: on, mode, step, memory, fans. The page shows it at once
    Q_PROPERTY(QVariantMap wanted READ wanted NOTIFY changed)

public:
    GameMode(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        setButtons(NoAdditionalButton);
        connect(&m_ask, &QProcess::finished, this, [this] {
            const QVariantMap now = QJsonDocument::fromJson(m_ask.readAllStandardOutput()).object().toVariantMap();
            // asked before the last click was done: the answer is old
            const bool fresh = m_fresh && !working();
            if (!now.isEmpty() && (now != m_facts || (fresh && !m_wanted.isEmpty()))) {
                m_facts = now;
                if (fresh) {
                    m_wanted.clear();
                }
                Q_EMIT changed();
            }
            if (!m_fresh) {
                ask();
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
    QVariantMap wanted() const { return m_wanted; }
    // clang-format on

    // "on", "off", "tune power", "tune off", "tune level 7", "tune memory on", "tune memory off", "fans hot", "fans full", "fans bios", "net ...", "extra test", "extra stop", "extra off". Clicks during a change wait
    // for it; only the last one of a kind counts.
    Q_INVOKABLE void act(const QString &what)
    {
        const QStringList w = what.split(QLatin1Char(' '));
        // the network part: "net mode game", "net order game,voice", "net hold on", "net test"
        const bool net = w[0] == QLatin1String("net");
        const bool extra = w[0] == QLatin1String("extra");
        const QString kind = extra ? w[0] : net ? QStringLiteral("net_") + w[1] : w[0] == QLatin1String("fans") ? w[0] : w.size() == 1 ? QStringLiteral("on") : w.size() == 2 ? QStringLiteral("mode") : w[1] == QLatin1String("level") ? QStringLiteral("step") : w[1];
        m_wanted[kind] = extra ? QVariant(w.value(1)) : net ? QVariant(w.value(2, QStringLiteral("on"))) : w.size() == 1 ? QVariant(what == QLatin1String("on")) : w.size() == 2 ? QVariant(w[1]) : w[1] == QLatin1String("level") ? QVariant(w[2].toInt()) : QVariant(w[2] == QLatin1String("on"));
        m_queue.removeIf([&](const auto &q) { return q.first == kind; });
        m_queue.append({kind, w});
        m_note.clear();
        next();
        Q_EMIT changed();
    }

Q_SIGNALS:
    void changed();

private:
    void next()
    {
        if (!working() && !m_queue.isEmpty()) {
            m_work.start(QStringLiteral("pkexec"), QStringList{QStringLiteral("/usr/lib/floppaos/gamemode")} + m_queue.takeFirst().second);
        }
    }
    void ask()
    {
        if (!working() && m_ask.state() == QProcess::NotRunning) {
            m_fresh = true;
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
        const QString said = QString::fromUtf8(m_work.readAllStandardOutput()).trimmed().section(QLatin1Char('\n'), -1);
        if (code != 0) {
            m_queue.clear();
            m_note = code == 126 ? QString() : said.startsWith(QLatin1String("error: ")) ? said.mid(7) : QStringLiteral("That could not be switched."); // 126: the password window was closed
        }
        m_fresh = false; // an answer that is on its way does not know about this yet
        // the process counts as running until this function is over; the service looks every 4 seconds
        for (const int wait : {0, 4500}) {
            QTimer::singleShot(wait, this, [this] {
                next();
                ask();
                Q_EMIT changed();
            });
        }
    }

    QVariantMap m_facts;
    QVariantList m_screens;
    QVariantMap m_wanted;
    QList<std::pair<QString, QStringList>> m_queue;
    bool m_fresh = true;
    QString m_note;
    QProcess m_ask, m_kscreen, m_work;
    QTimer m_look;
};

K_PLUGIN_CLASS_WITH_JSON(GameMode, "kcm_floppaos_gamemode.json")

#include "gamemode.moc"
