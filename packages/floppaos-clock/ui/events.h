// SPDX-License-Identifier: GPL-3.0-or-later
// What is on which day, from KDE's calendar add-ons (holidays, events of the calendar program, moon and seasons, other calendars): every
// add-on made for KDE's clock works here too.
#pragma once
#include <CalendarEvents/CalendarEventsPlugin>
#include <QDate>
#include <QMap>
#include <QMultiMap>
#include <QObject>
#include <QStringList>
#include <QVariantMap>
#include <QtQmlIntegration/qqmlintegration.h>

class QPluginLoader;

class Events : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    // the add-ons that are switched on, by their names
    Q_PROPERTY(QStringList plugins MEMBER m_wanted WRITE setPlugins NOTIFY pluginsChanged)
    // all there are: {id, name, text, icon, page, module, component}
    Q_PROPERTY(QVariantList all READ all CONSTANT)
    // day: {dots: [colors], count, small, tip}
    Q_PROPERTY(QVariantMap days MEMBER m_days NOTIFY daysChanged)
    // nothing is loaded before somebody looks at the calendar
    Q_PROPERTY(bool on MEMBER m_on WRITE setOn NOTIFY onChanged)
public:
    using Plugin = CalendarEvents::CalendarEventsPlugin;
    explicit Events(QObject *parent = nullptr) : QObject(parent) {}
    ~Events() override;
    void setPlugins(const QStringList &wanted);
    void setOn(bool on);
    static QVariantList all();
    // from this day on, 42 of them
    Q_INVOKABLE void show(const QString &first);
    // what is on a day, for ["agenda", ...] of the core
    Q_INVOKABLE QVariantList of(const QString &day) const;
Q_SIGNALS:
    void pluginsChanged();
    void daysChanged();
    void onChanged();

private:
    void load();
    void ask();
    void count();
    void soon();
    QStringList m_wanted;
    QMap<QString, QPluginLoader *> m_loaded;
    QDate m_first;
    QMultiMap<QDate, CalendarEvents::EventData> m_events;
    QMap<QDate, Plugin::SubLabel> m_labels;
    QMap<QDate, int> m_other;
    QVariantMap m_days;
    bool m_on = false, m_counts = false;
};
