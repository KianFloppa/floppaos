// SPDX-License-Identifier: GPL-2.0-or-later
// About this PC: read once from the kernel's own files, nothing is started in the background.
#include <KPluginFactory>
#include <KQuickConfigModule>
#include <QClipboard>
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>
#include <QRegularExpression>
#include <QScreen>
#include <QStorageInfo>
#include <QSysInfo>

class About : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(QString version READ version CONSTANT)
    Q_PROPERTY(QString updated READ updated CONSTANT)
    // [[name, value, more]]
    Q_PROPERTY(QVariantList parts READ parts NOTIFY changed)
    // [[name, good | bad | unknown, what]]
    Q_PROPERTY(QVariantList drives READ drives NOTIFY changed)
    Q_PROPERTY(QVariantList software READ software NOTIFY changed)
    // a report about a problem: its whole text, then its number or why it could not be sent
    Q_PROPERTY(QString report MEMBER m_report NOTIFY changed)
    Q_PROPERTY(QString sent MEMBER m_sent NOTIFY changed)
    Q_PROPERTY(QString unsent MEMBER m_unsent NOTIFY changed)

public:
    About(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        setButtons(NoAdditionalButton);
        // the graphics card's name comes from its driver
        connect(&m_vulkan, &QProcess::finished, this, [this] {
            QStringList names;
            QString name;
            const QStringList lines = QString::fromUtf8(m_vulkan.readAllStandardOutput()).split(QLatin1Char('\n'));
            for (const QString &l : lines) {
                const QString key = l.section(QLatin1Char('='), 0, 0).trimmed(), value = l.section(QLatin1Char('='), 1).trimmed();
                if (key == QLatin1String("deviceName")) {
                    name = value;
                    name.remove(QRegularExpression(QStringLiteral(" \\(RADV.*\\)")));
                } else if (key == QLatin1String("driverInfo") && !name.startsWith(QLatin1String("llvmpipe")) && !names.contains(name)) {
                    names << name;
                    m_driver = m_driver.isEmpty() ? value : m_driver;
                }
            }
            m_cards = names;
            Q_EMIT changed();
        });
        connect(&m_drives, &QProcess::finished, this, [this] {
            m_health = QJsonDocument::fromJson(m_drives.readAllStandardOutput()).object().value(QLatin1String("drives")).toArray().toVariantList();
            Q_EMIT changed();
        });
        m_drives.start(QStringLiteral("/usr/lib/floppaos/drive-health"), {});
        m_vulkan.start(QStringLiteral("vulkaninfo"), {QStringLiteral("--summary")});
        m_plasma.start(QStringLiteral("plasmashell"), {QStringLiteral("--version")});
        connect(&m_plasma, &QProcess::finished, this, [this] {
            m_desktop = QString::fromUtf8(m_plasma.readAllStandardOutput()).trimmed().section(QLatin1Char(' '), -1);
            Q_EMIT changed();
        });
    }

    QVariantList drives() const { return m_health; }
    QString version() const { return text(QStringLiteral("/usr/share/floppaos/version")); }
    QString updated() const { return text(QStringLiteral("/usr/share/floppaos/updated")); }

    QVariantList parts() const
    {
        QVariantList l;
        const QString cpu = text(QStringLiteral("/proc/cpuinfo"));
        const auto field = [](const QString &all, const QString &key) {
            return QRegularExpression(QLatin1Char('^') + key + QStringLiteral("\\s*:\\s*(.*)$"), QRegularExpression::MultilineOption).match(all).captured(1).trimmed();
        };
        QString name = field(cpu, QStringLiteral("model name"));
        name.remove(QRegularExpression(QStringLiteral(" \\d+-Core Processor|\\(R\\)|\\(TM\\)| CPU")));
        l << row("Processor", name, QStringLiteral("%1 cores, %2 threads").arg(field(cpu, QStringLiteral("cpu cores"))).arg(cpu.count(QLatin1String("processor\t"))));
        l << row("Graphics card", m_cards.isEmpty() ? (m_vulkan.state() == QProcess::NotRunning ? QStringLiteral("Not found") : QStringLiteral("...")) : m_cards.join(QStringLiteral(", ")), m_driver);
        const double kib = field(text(QStringLiteral("/proc/meminfo")), QStringLiteral("MemTotal")).section(QLatin1Char(' '), 0, 0).toDouble();
        // the firmware keeps a little for itself: 31 GB usable are 32 GB built in
        const int gb = qRound(kib / 1048576), step = gb > 12 ? 4 : 1;
        l << row("Memory", QStringLiteral("%1 GB").arg((gb + step - 1) / step * step), QStringLiteral("%1 GB usable").arg(kib / 1048576, 0, 'f', 1));
        const QString dmi = QStringLiteral("/sys/class/dmi/id/");
        QString vendor = text(dmi + QStringLiteral("board_vendor"));
        vendor.remove(QRegularExpression(QStringLiteral("(?i)tek computer inc\\.?|,? (inc|co|corporation|corp)\\b\\.?,?( ltd\\.?)?|micro-star international.*|technology")));
        l << row("Mainboard", QString(vendor.trimmed() + QLatin1Char(' ') + text(dmi + QStringLiteral("board_name"))).trimmed(), QStringLiteral("BIOS %1").arg(text(dmi + QStringLiteral("bios_version"))));
        const QDir blocks(QStringLiteral("/sys/block"));
        QStringList disks;
        for (const QString &d : blocks.entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
            const double size = text(blocks.filePath(d) + QStringLiteral("/size")).toDouble() * 512 / 1e9;
            const QString model = text(blocks.filePath(d) + QStringLiteral("/device/model"));
            if (size > 8 && !model.isEmpty() && text(blocks.filePath(d) + QStringLiteral("/removable")) != QLatin1String("1")) {
                disks << QStringLiteral("%1 (%2)").arg(model, size >= 950 ? QStringLiteral("%1 TB").arg(size / 1000, 0, 'g', 2) : QStringLiteral("%1 GB").arg(qRound(size)));
            }
        }
        const QStorageInfo root(QStringLiteral("/"));
        l << row("Drives", disks.join(QStringLiteral(", ")), QStringLiteral("FloppaOS: %1 of %2 GB free").arg(root.bytesAvailable() >> 30).arg(root.bytesTotal() >> 30));
        QStringList screens;
        for (const QScreen *s : QGuiApplication::screens()) {
            const QSize px = (QSizeF(s->size()) * s->devicePixelRatio()).toSize();
            screens << QStringLiteral("%1 %2 x %3, %4 Hz").arg(s->model().isEmpty() ? s->name() : s->model()).arg(px.width()).arg(px.height()).arg(qRound(s->refreshRate()));
        }
        l << row(screens.size() > 1 ? "Monitors" : "Monitor", screens.join(QStringLiteral(", ")), QString());
        return l;
    }
    QVariantList software() const
    {
        return {row("Kernel", QSysInfo::kernelVersion(), QString()), row("Desktop", QStringLiteral("Plasma ") + m_desktop, QString()), row("Qt", QString::fromLatin1(qVersion()), QString()),
                row("Display system", QGuiApplication::platformName().startsWith(QLatin1String("wayland")) ? QStringLiteral("Wayland") : QStringLiteral("X11"), QString())};
    }
    // "" for shown: collects the text. Otherwise exactly this text is sent. Only ever called by a button.
    Q_INVOKABLE void problem(const QString &what, const QString &shown = {})
    {
        auto p = new QProcess(this);
        connect(p, &QProcess::finished, this, [this, p] {
            const QJsonObject now = QJsonDocument::fromJson(p->readAllStandardOutput()).object();
            if (now.contains(QLatin1String("report"))) {
                m_report = now.value(QLatin1String("report")).toString();
            }
            m_sent = now.value(QLatin1String("sent")).toString();
            m_unsent = now.isEmpty() ? QStringLiteral("The report could not be made") : now.value(QLatin1String("unsent")).toString();
            p->deleteLater();
            Q_EMIT changed();
        });
        m_unsent.clear();
        if (shown.isEmpty()) {
            m_report.clear();
            m_sent.clear();
        }
        Q_EMIT changed();
        p->start(QStringLiteral("/usr/lib/floppaos/report"), {shown.isEmpty() ? QStringLiteral("problem") : QStringLiteral("--send")});
        p->write((shown.isEmpty() ? what : shown).toUtf8());
        p->closeWriteChannel();
    }
    Q_INVOKABLE void copy() const
    {
        QString t = QStringLiteral("FloppaOS ") + version() + QLatin1Char('\n');
        for (const QVariant &d : m_health) {
            t += QStringLiteral("Drive ") + d.toList().value(0).toString() + QStringLiteral(": ") + d.toList().value(1).toString() + QStringLiteral(", ") + d.toList().value(2).toString() + QLatin1Char('\n');
        }
        for (const QVariant &r : parts() + software()) {
            const QVariantList v = r.toList();
            t += v[0].toString() + QStringLiteral(": ") + v[1].toString() + (v[2].toString().isEmpty() ? QString() : QStringLiteral(" (") + v[2].toString() + QLatin1Char(')')) + QLatin1Char('\n');
        }
        QGuiApplication::clipboard()->setText(t);
    }

Q_SIGNALS:
    void changed();

private:
    static QString text(const QString &path)
    {
        QFile f(path);
        return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()).trimmed() : QString();
    }
    static QVariant row(const char *name, const QString &value, const QString &more)
    {
        return QVariantList{QString::fromLatin1(name), value, more};
    }

    QVariantList m_health;
    QProcess m_drives, m_vulkan, m_plasma;
    QStringList m_cards;
    QString m_driver, m_desktop, m_report, m_sent, m_unsent;
};

K_PLUGIN_CLASS_WITH_JSON(About, "kcm_floppaos_about.json")

#include "about.moc"
