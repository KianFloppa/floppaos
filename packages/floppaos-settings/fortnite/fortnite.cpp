// SPDX-License-Identifier: GPL-2.0-or-later
// The Fortnite mode page. The tool /usr/lib/floppaos/fortnite knows and does everything; this asks it and shows the answer.
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QQuickItem>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTimer>

class Fortnite : public KQuickConfigModule
{
    Q_OBJECT
    // the tool's answer to "status"
    Q_PROPERTY(QVariantMap status READ status NOTIFY changed)
    Q_PROPERTY(bool working READ working NOTIFY changed)
    Q_PROPERTY(QString problem READ problem NOTIFY changed)
    Q_PROPERTY(QString code READ code NOTIFY changed)

public:
    Fortnite(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        setButtons(NoAdditionalButton);
        connect(&m_ask, &QProcess::finished, this, [this] {
            const QVariantMap now = QJsonDocument::fromJson(m_ask.readAllStandardOutput()).object().toVariantMap();
            if (!now.isEmpty() && now != m_status) {
                m_status = now;
                Q_EMIT changed();
            }
        });
        connect(&m_work, &QProcess::finished, this, &Fortnite::done);
        connect(&m_work, &QProcess::errorOccurred, this, [this](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart) {
                done(1);
            }
        });
        m_look.setInterval(4000);
        // only while somebody looks at it: the answer costs the start of a program
        connect(&m_look, &QTimer::timeout, this, [this] {
            const QQuickItem *page = mainUi();
            if (page && page->isVisible() && page->window() && page->window()->isVisible()) {
                ask();
            }
        });
        m_look.start();
        ask();
    }

    // clang-format off
    QVariantMap status() const { return m_status; }
    bool working() const { return m_work.state() != QProcess::NotRunning; }
    QString problem() const { return m_problem; }
    QString code() const { return m_code; }
    // clang-format on

    // own-key, own-code: floppaos-secureboot, as root. on, off, forget-key, next: the tool, as root. restart, firmware, epic: here
    Q_INVOKABLE void act(const QString &what)
    {
        m_problem.clear();
        if (what == QLatin1String("restart")) {
            restart();
        } else if (what == QLatin1String("firmware")) {
            if (QProcess::execute(QStringLiteral("busctl"), {QStringLiteral("call"), QStringLiteral("--allow-interactive-authorization=yes"), QStringLiteral("org.freedesktop.login1"),
                                                            QStringLiteral("/org/freedesktop/login1"), QStringLiteral("org.freedesktop.login1.Manager"),
                                                            QStringLiteral("SetRebootToFirmwareSetup"), QStringLiteral("b"), QStringLiteral("true")}) == 0) {
                restart();
            } else {
                m_problem = QStringLiteral("This PC can't open its settings from here. Restart and press Del or F2 instead.");
            }
        } else if (what == QLatin1String("epic")) {
            const bool there = !QStandardPaths::findExecutable(QStringLiteral("epic-games")).isEmpty();
            QProcess::startDetached(there ? QStringLiteral("epic-games") : QStringLiteral("systemsettings"), there ? QStringList() : QStringList{QStringLiteral("kcm_floppaos_apps")});
        } else if (!working()) {
            m_asked = what;
            if (what == QLatin1String("own-key") || what == QLatin1String("own-code")) {
                m_work.start(QStringLiteral("pkexec"), {QStringLiteral("/usr/bin/floppaos-secureboot"), what == QLatin1String("own-key") ? QStringLiteral("setup") : QStringLiteral("enroll")});
            } else {
                m_work.start(QStringLiteral("pkexec"), {QStringLiteral("/usr/lib/floppaos/fortnite"), what});
            }
        }
        Q_EMIT changed();
    }

Q_SIGNALS:
    void changed();

private:
    void ask()
    {
        if (!working() && m_ask.state() == QProcess::NotRunning) {
            m_ask.start(QStringLiteral("/usr/lib/floppaos/fortnite-status"), QStringList());
        }
    }
    void restart()
    {
        QProcess::startDetached(QStringLiteral("gdbus"), {QStringLiteral("call"), QStringLiteral("--session"), QStringLiteral("--dest"), QStringLiteral("org.kde.Shutdown"),
                                                         QStringLiteral("--object-path"), QStringLiteral("/Shutdown"), QStringLiteral("--method"), QStringLiteral("org.kde.Shutdown.logoutAndReboot")});
    }
    void done(int code)
    {
        const QString out = QString::fromUtf8(m_work.readAllStandardOutput()).trimmed();
        const QString said = QString::fromUtf8(m_work.readAllStandardError()).trimmed().section(QLatin1Char('\n'), -1);
        if (code == 0 && m_asked == QLatin1String("forget-key")) {
            m_code = out.left(4) + QLatin1Char(' ') + out.mid(4);
        } else if (code == 0 && m_asked == QLatin1String("next")) {
            restart();
        } else if (code != 0 && code != 126) { // 126: the password window was closed
            m_problem = QStringLiteral("That did not work. ") + (said.isEmpty() ? QStringLiteral("Is the internet on?") : said);
        }
        Q_EMIT changed();
        // the process counts as running until this function is over
        QTimer::singleShot(0, this, [this] {
            Q_EMIT changed();
            ask();
        });
    }

    QVariantMap m_status;
    QString m_problem, m_code, m_asked;
    QProcess m_ask, m_work;
    QTimer m_look;
};

K_PLUGIN_CLASS_WITH_JSON(Fortnite, "kcm_floppaos_fortnite.json")

#include "fortnite.moc"
