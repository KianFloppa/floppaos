// SPDX-License-Identifier: GPL-2.0-or-later
// The start page of System Settings: the pages people need most, large, and two choices everybody makes once.
#include <KConfigGroup>
#include <KPluginFactory>
#include <KPluginMetaData>
#include <KQuickConfigModule>
#include <KSharedConfig>
#include <QFile>
#include <QProcess>
#include <QStandardPaths>

class Home : public KQuickConfigModule
{
    Q_OBJECT
    Q_PROPERTY(QString version READ version CONSTANT)
    // 0: none, 1: as KDE has it, smaller is faster
    Q_PROPERTY(qreal animation READ animation WRITE setAnimation NOTIFY changed)
    Q_PROPERTY(bool singleClick READ singleClick WRITE setSingleClick NOTIFY changed)

public:
    Home(QObject *parent, const KPluginMetaData &data)
        : KQuickConfigModule(parent, data)
    {
        setButtons(NoAdditionalButton);
    }

    QString version() const
    {
        QFile f(QStringLiteral("/usr/share/floppaos/version"));
        return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()).trimmed() : QString();
    }
    qreal animation() const
    {
        return group().readEntry("AnimationDurationFactor", 1.0);
    }
    void setAnimation(qreal factor)
    {
        KConfigGroup g = group();
        g.writeEntry("AnimationDurationFactor", factor, KConfig::Notify); // running programs hear it
        g.sync();
        Q_EMIT changed();
    }
    bool singleClick() const
    {
        return group().readEntry("SingleClick", false);
    }
    void setSingleClick(bool on)
    {
        KConfigGroup g = group();
        g.writeEntry("SingleClick", on, KConfig::Notify);
        g.sync();
        Q_EMIT changed();
    }
    // The page's icon, or nothing when this PC doesn't have the page
    Q_INVOKABLE QString icon(const QString &id) const
    {
        if (!id.startsWith(QLatin1String("kcm_"))) {
            return QStandardPaths::findExecutable(id).isEmpty() ? QString() : id;
        }
        for (const char *place : {"plasma/kcms/systemsettings", "plasma/kcms/systemsettings_qwidgets"}) {
            const KPluginMetaData page = KPluginMetaData::findPluginById(QLatin1String(place), id);
            if (page.isValid()) {
                return page.iconName();
            }
        }
        return {};
    }
    // Pages open in this window, FloppaOS's own programs beside it
    Q_INVOKABLE void open(const QString &id)
    {
        if (id.startsWith(QLatin1String("kcm_"))) {
            QProcess::startDetached(QStringLiteral("systemsettings"), {id});
        } else {
            QProcess::startDetached(id, {});
        }
    }

Q_SIGNALS:
    void changed();

private:
    static KConfigGroup group()
    {
        return KSharedConfig::openConfig(QStringLiteral("kdeglobals"))->group(QStringLiteral("KDE"));
    }
};

K_PLUGIN_CLASS_WITH_JSON(Home, "kcm_floppaos_home.json")

#include "home.moc"
