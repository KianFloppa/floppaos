// SPDX-License-Identifier: GPL-3.0-or-later
#include "tray.h"
#include "popup.h"
#include <KIO/ApplicationLauncherJob>
#include <KService>
#include <KWaylandExtras>
#include <KWindowSystem>
#include <QDBusConnection>
#include <QActionGroup>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QMenu>
#include <QQuickWindow>
#include <QUrl>

using namespace Qt::StringLiterals;

Tray::Tray(QObject *parent)
    : QObject(parent)
{
    m_core.setProcessChannelMode(QProcess::ForwardedErrorChannel);
    m_core.setProgram(qEnvironmentVariable("FLOPPAOS_TRAY", u"/usr/lib/floppaos/tray"_s));
    m_again.setSingleShot(true);
    m_again.setInterval(1500);
    connect(&m_again, &QTimer::timeout, this, &Tray::start);
    QDBusConnection::sessionBus().connect(QString(), u"/KIconLoader"_s, u"org.kde.KIconLoader"_s, u"iconChanged"_s, this, SLOT(newIcons(int)));
    connect(&m_core, &QProcess::readyReadStandardOutput, this, &Tray::read);
    const auto ended = [this] {
        shut();
        m_items.clear();
        Q_EMIT itemsChanged();
        // it has not said a word five times in a row: the taskbar gets KDE's tray back at its next start (desktop-switch looks for this line)
        if (++m_failed == 5) {
            qWarning("floppaos-part-broken: tray");
        }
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

// KDE's own loader forgets its drawings with the same message; only after that it is worth asking for them again
void Tray::newIcons(int group)
{
    if (group == 0) {
        QTimer::singleShot(200, this, &Tray::iconsNew);
    }
}

Tray::~Tray()
{
    delete m_menu;
    m_core.disconnect(this);
    m_core.closeWriteChannel(); // it ends by itself
    if (!m_core.waitForFinished(300)) {
        m_core.kill();
        m_core.waitForFinished(300);
    }
}

void Tray::start()
{
    m_core.start();
    tell({u"set"_s, m_wishes});
    tell({u"applets"_s, QVariant(m_applets)});
}

void Tray::setApplets(const QVariantList &l)
{
    m_applets = l;
    tell({u"applets"_s, QVariant(l)});
    Q_EMIT settingsChanged();
}

void Tray::setWishes(const QVariantMap &w)
{
    m_wishes = w;
    tell({u"set"_s, w});
    Q_EMIT settingsChanged();
}

void Tray::setStill(bool on)
{
    if (m_still != on) {
        m_still = on;
        tell({on ? u"open"_s : u"close"_s});
        Q_EMIT settingsChanged();
    }
}

void Tray::tell(const QVariantList &what)
{
    if (m_core.state() != QProcess::NotRunning) {
        m_core.write(QJsonDocument(QJsonArray::fromVariantList(what)).toJson(QJsonDocument::Compact) + '\n');
    }
}

void Tray::read()
{
    QJsonObject state;
    while (m_core.canReadLine()) {
        const QJsonObject o = QJsonDocument::fromJson(m_core.readLine()).object();
        const QString type = o["type"_L1].toString();
        if (type == "state"_L1) {
            state = o; // only the newest counts
        } else if (o["key"_L1].toString() != m_key) {
            continue;
        } else if (type == "menu"_L1) {
            menu(m_key, o["entries"_L1].toArray().toVariantList());
        } else if (type == "below"_L1 && m_menu) {
            const auto all = m_menu->findChildren<QMenu *>();
            for (QMenu *m : all) {
                if (m->property("id").toInt() == o["id"_L1].toInt()) {
                    fill(m, o["entries"_L1].toArray().toVariantList());
                }
            }
        } else if (type == "gone"_L1) {
            shut();
        }
    }
    if (!state.isEmpty()) {
        m_failed = 0;
        m_items = state["items"_L1].toArray().toVariantList();
        Q_EMIT itemsChanged();
    }
}

// With a token an app may bring its window to the front: this click has asked for it
void Tray::withToken(const std::function<void(const QString &)> &then)
{
    if (!KWindowSystem::isPlatformWayland()) {
        return then({});
    }
    KWaylandExtras::xdgActivationToken(m_at ? m_at->window() : nullptr, QString()).then(this, then);
}

void Tray::act(const QString &what, const QString &key, QQuickItem *at, bool inList)
{
    shut();
    m_key = key;
    m_at = at;
    m_inList = inList;
    const QPoint p = at && at->window() ? at->mapToGlobal(at->boundingRect().center()).toPoint() : QPoint();
    withToken([this, what, key, p](const QString &token) {
        tell({what, key, p.x(), p.y(), token});
    });
}

void Tray::scroll(const QString &key, int x, int y)
{
    if (y) {
        tell({u"scroll"_s, key, y, u"vertical"_s});
    }
    if (x) {
        tell({u"scroll"_s, key, x, u"horizontal"_s});
    }
}

void Tray::bring(const QString &id)
{
    const auto app = KService::serviceByDesktopName(id);
    if (!app) {
        return;
    }
    withToken([app](const QString &token) {
        auto *job = new KIO::ApplicationLauncherJob(app);
        job->setStartupId(token.toUtf8());
        job->start();
    });
}

void Tray::quit(const QString &id)
{
    tell({u"quit"_s, id});
}

QString Tray::icon(const QVariantMap &i) const
{
    const QString name = i["name"_L1].toString(), file = i["file"_L1].toString(), flat = name + "-symbolic"_L1;
    if (!name.isEmpty()) {
        // the one in the color of the words, when there is one
        if (!name.endsWith("-symbolic"_L1) && QIcon::hasThemeIcon(flat)) {
            return flat;
        }
        if (file.isEmpty() || QIcon::hasThemeIcon(name)) {
            return name;
        }
    }
    return file.isEmpty() ? QString() : QUrl::fromLocalFile(file).toString();
}

void Tray::shut()
{
    if (m_menu) {
        m_menu->close();
    }
    m_key.clear();
}

void Tray::menu(const QString &key, const QVariantList &entries)
{
    if (m_menu) {
        return fill(m_menu, entries);
    }
    if (entries.isEmpty() || !m_at || !m_at->window()) {
        return tell({u"shut"_s, key});
    }
    m_menu = new QMenu;
    m_menu->setAttribute(Qt::WA_DeleteOnClose);
    fill(m_menu, entries);
    connect(m_menu, &QMenu::aboutToHide, this, [this, key] {
        // a click on an entry comes after this
        QTimer::singleShot(0, this, [this, key] {
            tell({u"shut"_s, key});
        });
    });
    openMenu(m_menu, m_at, m_inList ? Qt::BottomEdge : Qt::Edge(m_side));
}

void Tray::fill(QMenu *menu, const QVariantList &entries)
{
    // the same entries as before: only what is written on them changes, and an open menu stays as it is
    const auto old = menu->actions();
    bool same = old.size() == entries.size();
    for (int i = 0; same && i < old.size(); i++) {
        const auto e = entries[i].toMap();
        same = old[i]->data() == e["id"_L1] && old[i]->isSeparator() == e.contains("line"_L1) && !!old[i]->menu() == e.contains("below"_L1);
    }
    if (!same) {
        menu->clear();
        qDeleteAll(menu->findChildren<QMenu *>(Qt::FindDirectChildrenOnly));
    }
    QActionGroup *one = nullptr;
    for (int i = 0; i < entries.size(); i++) {
        const auto e = entries[i].toMap();
        const int id = e["id"_L1].toInt();
        QAction *a = same ? old[i] : nullptr;
        if (!a) {
            if (e.contains("line"_L1)) {
                a = menu->addSeparator();
            } else if (e.contains("below"_L1)) {
                auto *m = new QMenu(menu);
                m->setAttribute(Qt::WA_TranslucentBackground);
                m->setProperty("id", id);
                connect(m, &QMenu::aboutToShow, this, [this, id, key = m_key] {
                    tell({u"below"_s, key, id});
                });
                a = menu->addMenu(m);
            } else {
                a = menu->addAction(QString());
                connect(a, &QAction::triggered, this, [this, id, key = m_key] {
                    withToken([this, id, key](const QString &token) {
                        tell({u"pick"_s, key, id, token});
                    });
                });
            }
            a->setData(e["id"_L1]);
        }
        if (a->isSeparator()) {
            one = nullptr;
            continue;
        }
        const QString keys = e["keys"_L1].toString(), sign = icon(e["icon"_L1].toMap()), mark = e["mark"_L1].toString();
        a->setText(e["text"_L1].toString() + (keys.isEmpty() ? QString() : u'\t' + keys));
        a->setEnabled(e["can"_L1].toBool());
        a->setIcon(sign.startsWith("file:"_L1) ? QIcon(QUrl(sign).toLocalFile()) : QIcon::fromTheme(sign));
        a->setCheckable(!mark.isEmpty());
        a->setChecked(e["on"_L1].toBool());
        if (mark == "radio"_L1 && !a->actionGroup()) {
            a->setActionGroup(one ? one : (one = new QActionGroup(menu)));
        }
        if (a->menu()) {
            fill(a->menu(), e["below"_L1].toList());
        }
    }
}
