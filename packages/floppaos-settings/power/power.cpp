// SPDX-License-Identifier: GPL-2.0-or-later
// The Power page. Plasma's own power service (powerdevil) does the work; this reads and writes its settings file and tells it.
#include <KConfigGroup>
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <KSharedConfig>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDir>
#include <QFile>
#include <QProcess>

class Power : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(bool battery READ battery CONSTANT)
    Q_PROPERTY(bool lid READ lid CONSTANT)
    Q_PROPERTY(int percent READ percent CONSTANT)
    Q_PROPERTY(bool plugged READ plugged CONSTANT)
    Q_PROPERTY(QString starts READ starts NOTIFY startsChanged)

public:
    Power(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
        , m_config(KSharedConfig::openConfig(QStringLiteral("powerdevilrc"), KConfig::SimpleConfig | KConfig::CascadeConfig))
    {
        // everything counts at once
        setButtons(NoAdditionalButton);
        const QDir all(QStringLiteral("/sys/class/power_supply"));
        for (const QString &name : all.entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
            const auto get = [&](const char *what) {
                QFile f(all.filePath(name) + QLatin1Char('/') + QLatin1String(what));
                return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()).trimmed() : QString();
            };
            // a mouse or a controller with a battery of its own is no laptop
            if (get("type") == QLatin1String("Battery") && get("scope") != QLatin1String("Device")) {
                m_battery = true;
                m_percent = get("capacity").toInt();
                m_plugged = get("status") != QLatin1String("Discharging");
            }
        }
        m_lid = !QDir(QStringLiteral("/proc/acpi/button/lid")).entryList(QDir::Dirs | QDir::NoDotAndDotDot).isEmpty();
    }

    // clang-format off
    bool battery() const { return m_battery; }
    bool lid() const { return m_lid; }
    int percent() const { return m_percent; }
    bool plugged() const { return m_plugged; }
    // clang-format on

    // power: AC, Battery or LowBattery
    Q_INVOKABLE QString read(const QString &power, const QString &group, const QString &key) const
    {
        return m_config->group(power).group(group).readEntry(key, QString());
    }
    // values: "group/key": value
    Q_INVOKABLE bool write(const QString &power, const QVariantMap &values)
    {
        for (auto i = values.begin(); i != values.end(); ++i) {
            const QStringList at = i.key().split(QLatin1Char('/'));
            m_config->group(power).group(at.value(0)).writeEntry(at.value(1), i.value().toString());
        }
        const bool ok = m_config->sync();
        QDBusConnection::sessionBus().send(QDBusMessage::createMethodCall(QStringLiteral("org.kde.Solid.PowerManagement"),
                                                                          QStringLiteral("/org/kde/Solid/PowerManagement"),
                                                                          QStringLiteral("org.kde.Solid.PowerManagement"),
                                                                          QStringLiteral("refreshStatus")));
        return ok;
    }

    // What the PC starts by itself: "floppaos 5", "windows 5", "ask 5" (the seconds the boot menu waits), or nothing without Windows
    QString starts() const { return run(QStringLiteral("/usr/lib/floppaos/restart-into"), {QStringLiteral("starts")}); }
    Q_INVOKABLE bool setStarts(const QString &what, int seconds)
    {
        const bool ok = QProcess::execute(QStringLiteral("pkexec"), {QStringLiteral("/usr/lib/floppaos/restart-into"), QStringLiteral("start"), what, QString::number(seconds)}) == 0;
        Q_EMIT startsChanged();
        return ok;
    }

Q_SIGNALS:
    void startsChanged();

private:
    static QString run(const QString &program, const QStringList &args)
    {
        QProcess p;
        p.start(program, args);
        return p.waitForFinished(3000) && p.exitCode() == 0 ? QString::fromUtf8(p.readAllStandardOutput()).trimmed() : QString();
    }

    KSharedConfig::Ptr m_config;
    bool m_battery = false, m_lid = false, m_plugged = true;
    int m_percent = 0;
};

K_PLUGIN_CLASS_WITH_JSON(Power, "kcm_floppaos_power.json")

#include "power.moc"
