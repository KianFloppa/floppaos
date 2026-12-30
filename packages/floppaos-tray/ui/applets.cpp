// SPDX-License-Identifier: GPL-3.0-or-later
#include "applets.h"
#include "popup.h"
#include <KConfigGroup>
#include <KPluginMetaData>
#include <Plasma/Applet>
#include <Plasma/Containment>
#include <Plasma/PluginLoader>
#include <PlasmaQuick/AppletQuickItem>
#include <QAction>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusServiceWatcher>
#include <QMenu>
#include <QRegularExpression>
#include <QTimer>

using namespace Qt::StringLiterals;

Applets::Applets(QObject *parent)
    : QObject(parent)
{
    look();
    // a panel is installed or taken away while the taskbar runs
    for (const auto &what : {u"packageInstalled"_s, u"packageUpdated"_s, u"packageUninstalled"_s}) {
        QDBusConnection::sessionBus().connect(QString(), u"/KPackage/Plasma/Applet"_s, u"org.kde.plasma.kpackage"_s, what, this, SIGNAL(trayChanged()));
    }
    connect(this, &Applets::trayChanged, this, [this] {
        look();
        sync();
    });
}

// What there is, and the services that some of it needs
void Applets::look()
{
    m_kinds.clear();
    const auto all = Plasma::PluginLoader::self()->listAppletMetaData(QString());
    QSet<QString> services;
    for (const KPluginMetaData &m : all) {
        const QString category = m.value(u"X-Plasma-NotificationAreaCategory");
        if (!category.isEmpty()) {
            const QString service = m.value(u"X-Plasma-DBusActivationService");
            m_kinds.insert(m.pluginId(), {m.name(), m.iconName(), category, service, m.isEnabledByDefault(), m.value(u"X-FloppaOS-Replaces", QStringList())});
            if (!service.isEmpty()) {
                services.insert(service);
            }
        }
    }
    static const QString mine = u"services"_s;
    delete findChild<QObject *>(mine);
    auto *group = new QObject(this);
    group->setObjectName(mine);
    for (const auto &bus : {QDBusConnection::sessionBus(), QDBusConnection::systemBus()}) {
        auto *w = new QDBusServiceWatcher(group);
        w->setConnection(bus);
        for (QString s : services) {
            w->addWatchedService(s.replace(".*"_L1, "*"_L1));
        }
        connect(w, &QDBusServiceWatcher::serviceRegistered, this, [this](const QString &s) { names({s}); });
        connect(w, &QDBusServiceWatcher::serviceUnregistered, this, [this](const QString &s) {
            m_running.remove(s);
            sync();
        });
        auto *c = new QDBusPendingCallWatcher(bus.asyncCall(QDBusMessage::createMethodCall(u"org.freedesktop.DBus"_s, u"/org/freedesktop/DBus"_s, u"org.freedesktop.DBus"_s, u"ListNames"_s)), group);
        connect(c, &QDBusPendingCallWatcher::finished, this, [this](QDBusPendingCallWatcher *c) {
            names(QDBusPendingReply<QStringList>(*c).value());
            c->deleteLater();
        });
    }
}

void Applets::names(const QStringList &l)
{
    for (const QString &n : l) {
        if (!n.startsWith(u':')) {
            m_running.insert(n);
        }
    }
    sync();
}

bool Applets::wanted(const QString &id) const
{
    const auto k = m_kinds.constFind(id);
    if (k == m_kinds.constEnd() || !m_on.contains(id)) {
        return false;
    }
    if (k->service.isEmpty()) {
        return true;
    }
    const auto name = QRegularExpression::fromWildcard(k->service);
    return std::any_of(m_running.begin(), m_running.end(), [&](const QString &n) { return name.match(n).hasMatch(); });
}

void Applets::setTray(QQuickItem *tray)
{
    auto *i = qobject_cast<PlasmaQuick::AppletQuickItem *>(tray);
    auto *home = i ? qobject_cast<Plasma::Containment *>(i->applet()) : nullptr;
    if (!home || m_home) {
        return;
    }
    m_tray = tray;
    m_home = home;
    // panels leave out their own title and gear, the window of the tray has them
    home->setContainmentDisplayHints(home->containmentDisplayHints() | Plasma::Types::ContainmentDrawsPlasmoidHeading | Plasma::Types::ContainmentForcesSquarePlasmoids);
    // Plasma has brought back what was there the last time
    const auto l = home->applets();
    for (Plasma::Applet *a : l) {
        take(a);
    }
    connect(home, &Plasma::Containment::appletAdded, this, [this](Plasma::Applet *a) {
        take(a);
        Q_EMIT listChanged();
    });
    connect(home, &Plasma::Containment::appletRemoved, this, &Applets::listChanged);
    sync();
}

void Applets::setOn(const QStringList &on)
{
    if (m_on != on) {
        m_on = on;
        Q_EMIT onChanged();
        sync();
    }
}

void Applets::take(Plasma::Applet *a)
{
    m_numbers.insert(a->pluginMetaData().pluginId(), a->id());
    // the shortcut of a panel is not the shortcut of the tray
    disconnect(a, &Plasma::Applet::activated, m_home, &Plasma::Applet::activated);
    connect(a, &Plasma::Applet::statusChanged, this, &Applets::listChanged);
    connect(a, &Plasma::Applet::titleChanged, this, &Applets::listChanged);
}

void Applets::drop(Plasma::Applet *a, bool forget)
{
    if (PlasmaQuick::AppletQuickItem::hasItemForApplet(a)) {
        Q_EMIT leaving(PlasmaQuick::AppletQuickItem::itemForApplet(a));
    }
    if (forget) {
        m_numbers.remove(a->pluginMetaData().pluginId());
        a->config().parent().deleteGroup();
    }
    delete a;
}

// Loads what is wanted and not there, takes away what is there and not wanted
void Applets::sync()
{
    if (!m_home || m_kinds.isEmpty()) {
        return;
    }
    QSet<QString> there;
    const auto l = m_home->applets();
    for (Plasma::Applet *a : l) {
        const QString id = a->pluginMetaData().isValid() ? a->pluginMetaData().pluginId() : QString();
        if (a->destroyed()) {
            continue;
        }
        if (!wanted(id) || there.contains(id)) {
            // one that only waits for its service comes back with its settings
            drop(a, !m_on.contains(id) || !m_kinds.contains(id) || there.contains(id));
        } else {
            there.insert(id);
        }
    }
    static const QString always = u"org.kde.plasma:force-create"_s; // also when the widgets are locked
    for (const QString &id : std::as_const(m_on)) {
        if (there.contains(id) || !wanted(id)) {
            continue;
        }
        there.insert(id);
        if (const uint n = m_numbers.value(id)) {
            auto a = Plasma::PluginLoader::self()->loadApplet(id, n);
            if (a) {
                a->setProperty(always.toLatin1().constData(), true);
                m_home->addApplet(std::move(a));
            }
        } else {
            m_home->createApplet(id, {always});
        }
    }
    Q_EMIT listChanged();
}

Plasma::Applet *Applets::applet(const QString &id) const
{
    if (m_home) {
        const auto l = m_home->applets();
        for (Plasma::Applet *a : l) {
            if (a->pluginMetaData().pluginId() == id && !a->destroyed()) {
                return a;
            }
        }
    }
    return nullptr;
}

QVariantList Applets::list() const
{
    QVariantList l;
    if (!m_home) {
        return l;
    }
    const auto all = m_home->applets();
    for (Plasma::Applet *a : all) {
        const QString id = a->pluginMetaData().pluginId();
        if (a->destroyed() || !m_kinds.contains(id)) {
            continue;
        }
        QString status = u"active"_s;
        switch (a->status()) {
        case Plasma::Types::PassiveStatus:
            status = u"passive"_s;
            break;
        case Plasma::Types::HiddenStatus:
            status = u"hidden"_s;
            break;
        case Plasma::Types::NeedsAttentionStatus:
        case Plasma::Types::RequiresAttentionStatus:
            status = u"attention"_s;
            break;
        default:
            break;
        }
        // in the order of their kind of name, not of the title: that one may change with every song
        l << QVariantMap{{u"id"_s, id}, {u"title"_s, m_kinds[id].title}, {u"category"_s, m_kinds[id].category}, {u"status"_s, status}};
    }
    return l;
}

QVariantList Applets::all() const
{
    QVariantList l;
    for (auto k = m_kinds.begin(); k != m_kinds.end(); ++k) {
        l << QVariantMap{{u"id"_s, k.key()}, {u"title"_s, k->title}, {u"icon"_s, k->icon}, {u"category"_s, k->category}, {u"plain"_s, k->plain}, {u"replaces"_s, k->replaces}};
    }
    return l;
}

QQuickItem *Applets::item(const QString &id) const
{
    Plasma::Applet *a = applet(id);
    return a ? PlasmaQuick::AppletQuickItem::itemForApplet(a) : nullptr;
}

void Applets::menu(const QString &id, QQuickItem *at, int side)
{
    Plasma::Applet *a = applet(id);
    if (!a) {
        return;
    }
    Q_EMIT a->contextualActionsAboutToShow();
    auto *menu = new QMenu;
    menu->setAttribute(Qt::WA_DeleteOnClose);
    connect(a, &QObject::destroyed, menu, &QMenu::close);
    auto l = a->contextualActions();
    l << a->internalAction(u"configure"_s);
    for (QAction *x : std::as_const(l)) {
        if (x) {
            menu->addAction(x);
        }
    }
    const auto shown = menu->actions();
    if (std::none_of(shown.begin(), shown.end(), [](QAction *x) { return x->isVisible() && !x->isSeparator(); })) {
        delete menu;
        return;
    }
    openMenu(menu, at, Qt::Edge(side));
}
