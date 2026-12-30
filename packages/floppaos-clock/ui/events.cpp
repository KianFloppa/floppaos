// SPDX-License-Identifier: GPL-3.0-or-later
#include "events.h"
#include <KPluginMetaData>
#include <QDir>
#include <QPluginLoader>

using namespace Qt::StringLiterals;
using CalendarEvents::EventData;

static Events::Plugin *plugin(QPluginLoader *l) { return qobject_cast<Events::Plugin *>(l->instance()); }

Events::~Events()
{
    for (auto l : std::as_const(m_loaded)) {
        l->unload();
        delete l;
    }
}

QVariantList Events::all()
{
    QVariantList l;
    const auto found = KPluginMetaData::findPlugins(u"plasmacalendarplugins"_s);
    for (const auto &p : found) {
        const QString page = p.value(u"X-KDE-PlasmaCalendar-ConfigUi");
        l << QVariantMap{{u"id"_s, p.pluginId()}, {u"name"_s, p.name()}, {u"text"_s, p.description()}, {u"icon"_s, p.iconName()},
                         {u"page"_s, page.isEmpty() ? QString() : u"file://"_s + p.fileName().section(u'/', 0, -2) + u'/' + page},
                         {u"module"_s, p.value(u"X-KDE-PlasmaCalendar-ConfigUi-Module")}, {u"component"_s, p.value(u"X-KDE-PlasmaCalendar-ConfigUi-Component")}};
    }
    std::ranges::sort(l, {}, [](const QVariant &v) { return v.toMap()[u"name"_s].toString(); });
    return l;
}

void Events::setPlugins(const QStringList &wanted)
{
    if (std::exchange(m_wanted, wanted) != wanted) {
        load();
        Q_EMIT pluginsChanged();
    }
}

void Events::setOn(bool on)
{
    if (std::exchange(m_on, on) != on) {
        load();
        Q_EMIT onChanged();
    }
}

void Events::load()
{
    if (!m_on) {
        return; // what is loaded stays: opening it again is quick
    }
    for (auto i = m_loaded.begin(); i != m_loaded.end();) {
        if (m_wanted.contains(i.key())) {
            ++i;
            continue;
        }
        if (auto p = plugin(*i)) {
            p->disconnect(this);
        }
        (*i)->unload();
        delete *i;
        i = m_loaded.erase(i);
    }
    for (const QString &id : std::as_const(m_wanted)) {
        if (m_loaded.contains(id) || id.contains(u'/')) {
            continue;
        }
        auto l = new QPluginLoader(u"plasmacalendarplugins/"_s + id);
        auto p = plugin(l);
        if (!p) {
            qWarning("floppaos-clock: the add-on %s did not start: %s", qPrintable(id), qPrintable(l->errorString()));
            delete l;
            continue;
        }
        m_loaded[id] = l;
        connect(p, &Plugin::dataReady, this, [this](const QMultiHash<QDate, EventData> &data) {
            for (auto i = data.cbegin(); i != data.cend(); ++i) {
                // some say everything again when one thing changes
                const auto there = m_events.values(i.key());
                const bool twice = std::ranges::any_of(there, [&](const EventData &e) { return e.uid() == i->uid() && e.title() == i->title() && e.startDateTime() == i->startDateTime(); });
                if (!twice && m_first.isValid() && i.key() >= m_first && i.key() < m_first.addDays(42)) {
                    m_events.insert(i.key(), i.value());
                }
            }
            soon();
        });
        connect(p, &Plugin::eventModified, this, [this](const EventData &e) {
            for (auto &old : m_events) {
                if (old.uid() == e.uid()) {
                    old = e;
                }
            }
            soon();
        });
        connect(p, &Plugin::eventRemoved, this, [this](const QString &uid) {
            m_events.removeIf([&uid](const auto &i) { return i.value().uid() == uid; });
            soon();
        });
        connect(p, &Plugin::alternateCalendarDateReady, this, [this](const QHash<QDate, QCalendar::YearMonthDay> &data) {
            for (auto i = data.cbegin(); i != data.cend(); ++i) {
                m_other[i.key()] = i->day;
            }
            soon();
        });
        connect(p, &Plugin::subLabelReady, this, [this](const QHash<QDate, Plugin::SubLabel> &data) {
            // two add-ons for one day: the more important one is first, the other fills what it leaves empty
            for (auto i = data.cbegin(); i != data.cend(); ++i) {
                Plugin::SubLabel best = i.value();
                if (const auto old = m_labels.constFind(i.key()); old != m_labels.cend()) {
                    Plugin::SubLabel less = *old;
                    if (best.priority <= less.priority) {
                        std::swap(best, less);
                    }
                    best.label = best.label.isEmpty() ? less.label : best.label;
                    best.dayLabel = best.dayLabel.isEmpty() ? less.dayLabel : best.dayLabel;
                }
                m_labels[i.key()] = best;
            }
            soon();
        });
    }
    ask();
}

void Events::show(const QString &first)
{
    const QDate d = QDate::fromString(first, Qt::ISODate);
    if (std::exchange(m_first, d) != d) {
        ask();
    }
}

void Events::ask()
{
    if (!m_first.isValid() || !m_on) {
        return;
    }
    m_events.clear();
    m_labels.clear();
    m_other.clear();
    for (auto l : std::as_const(m_loaded)) {
        if (auto p = plugin(l)) {
            p->loadEventsForDateRange(m_first, m_first.addDays(42));
        }
    }
    soon();
}

// many add-ons speak many times: it is counted once
void Events::soon()
{
    if (!std::exchange(m_counts, true)) {
        QMetaObject::invokeMethod(this, &Events::count, Qt::QueuedConnection);
    }
}

void Events::count()
{
    m_counts = false;
    m_days.clear();
    for (int i = 0; m_first.isValid() && i < 42; ++i) {
        const QDate d = m_first.addDays(i);
        QStringList dots;
        const auto events = m_events.values(d);
        for (const auto &e : events) {
            dots << e.eventColor();
        }
        const auto label = m_labels.value(d);
        QString small = label.dayLabel;
        if (small.isEmpty() && m_other.contains(d)) {
            small = QString::number(m_other[d]);
        }
        if (!dots.isEmpty() || !small.isEmpty() || !label.label.isEmpty()) {
            m_days[d.toString(Qt::ISODate)] = QVariantMap{{u"dots"_s, dots.size() > 5 ? QStringList() : dots}, {u"count"_s, dots.size()}, {u"small"_s, small}, {u"tip"_s, label.label}};
        }
    }
    Q_EMIT daysChanged();
}

QVariantList Events::of(const QString &day) const
{
    QVariantList l;
    const auto events = m_events.values(QDate::fromString(day, Qt::ISODate));
    for (const auto &e : events) {
        l << QVariantMap{{u"kind"_s, int(e.type())}, {u"title"_s, e.title()}, {u"text"_s, e.description()}, {u"color"_s, e.eventColor()}, {u"whole"_s, e.isAllDay()},
                         {u"start"_s, e.startDateTime().toMSecsSinceEpoch()}, {u"end"_s, e.endDateTime().toMSecsSinceEpoch()}};
    }
    return l;
}
