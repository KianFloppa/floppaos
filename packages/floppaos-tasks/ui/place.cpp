// SPDX-License-Identifier: GPL-3.0-or-later
#include "place.h"
#include "plasma-window-management-client-protocol.h"
#include <QGuiApplication>
#include <QHash>
#include <QPointer>
#include <QWindow>
#include <qpa/qplatformnativeinterface.h>

namespace
{
struct One {
    QPointer<QWindow> bar;
    QRect at;
};
org_kde_plasma_window_management *manager = nullptr;
QHash<QString, One> waiting, said; // said: the same place is not told twice

// KWin also tells about all windows here. That is the work of the core: nothing is done with it
const org_kde_plasma_window_management_listener quiet = {
    .show_desktop_changed = [](void *, org_kde_plasma_window_management *, uint32_t) {},
    .window = [](void *, org_kde_plasma_window_management *, uint32_t) {},
    .stacking_order_changed = [](void *, org_kde_plasma_window_management *, wl_array *) {},
    .stacking_order_uuid_changed = [](void *, org_kde_plasma_window_management *, const char *) {},
    .window_with_uuid = [](void *, org_kde_plasma_window_management *, uint32_t, const char *) {},
    .stacking_order_changed_2 = [](void *, org_kde_plasma_window_management *) {},
};

void send(const QString &window, const One &one)
{
    auto *surface = one.bar ? static_cast<wl_surface *>(QGuiApplication::platformNativeInterface()->nativeResourceForWindow("surface", one.bar)) : nullptr;
    if (!surface) {
        return;
    }
    auto *w = org_kde_plasma_window_management_get_window_by_uuid(manager, window.toUtf8().constData());
    org_kde_plasma_window_set_minimized_geometry(w, surface, one.at.x(), one.at.y(), one.at.width(), one.at.height());
    org_kde_plasma_window_destroy(w); // KWin keeps the place, also without us holding the window
}

const wl_registry_listener finder = {
    .global = [](void *, wl_registry *registry, uint32_t name, const char *interface, uint32_t version) {
        if (!manager && !qstrcmp(interface, org_kde_plasma_window_management_interface.name) && version >= 17) {
            manager = static_cast<org_kde_plasma_window_management *>(wl_registry_bind(registry, name, &org_kde_plasma_window_management_interface, 17));
            org_kde_plasma_window_management_add_listener(manager, &quiet, nullptr);
            for (auto i = waiting.cbegin(); i != waiting.cend(); ++i) {
                send(i.key(), i.value());
            }
            waiting.clear();
        }
    },
    .global_remove = [](void *, wl_registry *, uint32_t) {},
};
}

void Place::set(const QString &window, QWindow *bar, const QRect &at)
{
    auto *wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>();
    if (!wayland) {
        return;
    }
    const auto old = said.constFind(window);
    if (old != said.cend() && old->bar == bar && old->at == at) {
        return;
    }
    if (said.size() > 500) {
        said.clear();
    }
    said[window] = {bar, at};
    if (manager) {
        send(window, {bar, at});
        return;
    }
    waiting[window] = {bar, at};
    static wl_registry *registry = nullptr;
    if (!registry) {
        registry = wl_display_get_registry(wayland->display());
        wl_registry_add_listener(registry, &finder, nullptr);
    }
}
