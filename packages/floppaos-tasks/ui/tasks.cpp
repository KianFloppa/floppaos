// SPDX-License-Identifier: GPL-3.0-or-later
#include "tasks.h"
#include "place.h"
#include <KApplicationTrader>
#include <KConfigGroup>
#include <KDesktopFile>
#include <KIO/ApplicationLauncherJob>
#include <KIO/OpenUrlJob>
#include <KNotificationJobUiDelegate>
#include <KService>
#include <KSharedConfig>
#include <QAction>
#include <QGuiApplication>
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QIcon>
#include <QMouseEvent>
#include <QProcess>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>
#include <algorithm>

Tasks::Tasks(QObject *parent)
    : QAbstractListModel(parent)
    , m_core(Core::get())
{
    m_core->add(this);
    m_later.setSingleShot(true);
    m_later.setInterval(0);
    connect(&m_later, &QTimer::timeout, this, &Tasks::build);
    connect(m_core.get(), &Core::changed, this, &Tasks::build);
    connect(this, &Tasks::rulesChanged, this, [this] { m_later.start(); });
    m_later.start();
    QDBusConnection::sessionBus().connect(QString(), u"/KIconLoader"_s, u"org.kde.KIconLoader"_s, u"iconChanged"_s, this, SLOT(newIcons(int)));
}

// KDE's own loader forgets its drawings with the same message; only after that it is worth asking for them again
void Tasks::newIcons(int group)
{
    if (group == 0) {
        QTimer::singleShot(200, this, &Tasks::iconsNew);
    }
}

Tasks::~Tasks()
{
    m_core->remove(this);
}

// ---- which apps, which windows

QString Tasks::idOf(const QString &launcher)
{
    const QString l = launcher.section(u'\n', -1);
    if (l.startsWith("applications:"_L1)) {
        return l.mid(13);
    }
    if (l.startsWith("preferred://"_L1)) {
        const QString what = l.mid(12);
        if (what == "terminal"_L1) {
            const auto s = KSharedConfig::openConfig(u"kdeglobals"_s)->group(u"General"_s).readEntry("TerminalService", QString());
            return s.isEmpty() ? u"org.kde.konsole.desktop"_s : s;
        }
        const QString type = what == "browser"_L1 ? u"x-scheme-handler/http"_s : what == "filemanager"_L1 ? u"inode/directory"_s : what == "mailer"_L1 ? u"x-scheme-handler/mailto"_s : QString();
        const auto s = type.isEmpty() ? KService::Ptr() : KApplicationTrader::preferredService(type);
        return s ? s->storageId() : QString();
    }
    const QUrl url(l);
    if (url.isLocalFile() || l.startsWith(u'/')) {
        const QString path = url.isLocalFile() ? url.toLocalFile() : l;
        const auto s = KService::serviceByDesktopPath(path);
        return s && QStandardPaths::locate(QStandardPaths::ApplicationsLocation, s->storageId()) == path ? s->storageId() : path;
    }
    return l;
}

QString Tasks::launcherOf(const QString &id)
{
    return id.startsWith(u'/') ? QUrl::fromLocalFile(id).toString() : u"applications:"_s + id;
}

bool Tasks::same(const QString &launcher, const Row &row)
{
    const QString own = row.about["launcher"_L1].toString();
    return (!own.isEmpty() && launcher.section(u'\n', -1) == own) || idOf(launcher) == row.app;
}

QString Tasks::desktopOf(const QString &screen) const
{
    for (const auto &s : m_core->state["screens"_L1].toArray()) {
        if (s["name"_L1].toString() == screen && !s["desktop"_L1].toString().isEmpty()) {
            return s["desktop"_L1].toString();
        }
    }
    return m_core->state["desktop"_L1].toString();
}

KService::Ptr Tasks::serviceOf(const Row &row)
{
    const QString file = row.about["file"_L1].toString();
    const QString id = !file.isEmpty() ? file : row.app;
    if (id.startsWith(u'/')) {
        const auto known = KService::serviceByDesktopPath(id);
        return known ? known : KDesktopFile::isDesktopFile(id) ? KService::Ptr(new KService(id)) : KService::Ptr(new KService(id.section(u'/', -1), id, QString()));
    }
    return KService::serviceByStorageId(id);
}

void Tasks::setLaunchers(const QStringList &list)
{
    if (!m_first && list == m_launchers) {
        return;
    }
    m_launchers = list;
    QStringList pins;
    for (const auto &l : list) {
        // KDE can bind an app to an activity: "[ids]\napplications:x.desktop"
        const QString pin = l.section(u'\n', -1);
        if (!pin.isEmpty() && !pins.contains(pin)) {
            pins << pin;
        }
    }
    m_first = false;
    m_pins = pins;
    m_core->setPins(this, pins);
    Q_EMIT launchersChanged();
}

void Tasks::edit(const QStringList &list)
{
    setLaunchers(list);
    Q_EMIT launchersEdited(list);
}

void Tasks::build()
{
    if (!m_core->ready) {
        if (m_core->broken) {
            Q_EMIT stateChanged();
        }
        return;
    }
    bool still = false, attention = false;
    QStringList pins; // the app that each pin of this taskbar means
    for (const auto &l : std::as_const(m_pins)) {
        pins << idOf(l);
    }
    QStringList pinned(m_pins.size());
    QSet<QString> known; // all apps and windows there are, also those that this taskbar does not show now
    QList<Row> apps;
    for (const auto &v : m_core->state["apps"_L1].toArray()) {
        Row r;
        r.about = v.toObject();
        r.windows = r.about.take("windows"_L1).toArray();
        r.app = r.key = r.about["id"_L1].toString();
        for (qsizetype i = r.windows.size(); i-- > 0;) {
            const QJsonObject w = r.windows[i].toObject();
            known << w["id"_L1].toString();
            const bool asks = w["attention"_L1].toBool(), here = w["screen"_L1].toString() == m_screen;
            still |= w["active"_L1].toBool() && w["fullscreen"_L1].toBool();
            const QJsonArray on = w["desktops"_L1].toArray();
            const bool shown = (!m_onlyScreen || m_screen.isEmpty() || here || w["screen"_L1].toString().isEmpty())
                && (!m_onlyDesktop || asks || w["allDesktops"_L1].toBool() || on.isEmpty() || on.contains(desktopOf(w["screen"_L1].toString()))) && (!m_onlyMinimized || w["minimized"_L1].toBool());
            if (!shown) {
                r.windows.removeAt(i);
            } else {
                attention |= asks;
            }
        }
        attention |= r.about["urgent"_L1].toBool();
        known << r.app;
        // the core says what is pinned on any taskbar
        auto pin = pins.indexOf(r.app);
        if (const QString own = r.about["launcher"_L1].toString(); pin < 0 && !own.isEmpty()) {
            pin = m_pins.indexOf(own);
        }
        r.about["pinned"_L1] = pin >= 0;
        if (pin >= 0) {
            pinned[pin] = r.app;
        }
        if (r.windows.isEmpty() && !r.about["pinned"_L1].toBool()) {
            if (!r.about["starting"_L1].toBool() && !m_core->isStarting(r.app)) {
                continue;
            }
        }
        r.starting = r.windows.isEmpty() && (r.about["starting"_L1].toBool() || m_core->isStarting(r.app));
        apps << r;
    }
    if (m_sorting == 2) {
        std::stable_sort(apps.begin(), apps.end(), [](const Row &a, const Row &b) { return QString::localeAwareCompare(a.about["name"_L1].toString(), b.about["name"_L1].toString()) < 0; });
    } else if (m_sorting == 3) {
        QStringList ids;
        for (const auto &d : m_core->state["desktops"_L1].toArray()) {
            ids << d["id"_L1].toString();
        }
        const auto place = [&](const Row &r) { return r.windows.isEmpty() ? -1 : int(ids.indexOf(r.windows[0]["desktops"_L1][0].toString())); };
        std::stable_sort(apps.begin(), apps.end(), [&](const Row &a, const Row &b) { return place(a) < place(b); });
    }
    // with names the windows of an app stand side by side while there is room
    qsizetype all = 0;
    for (const auto &r : apps) {
        all += qMax<qsizetype>(1, r.windows.size());
    }
    const bool split = !m_group || (m_room > 0 && all <= m_room);
    QList<Row> rows;
    for (auto &r : apps) {
        r.spot = r.app;
        if (r.windows.size() < 2 || !(split || m_apart.contains(r.app))) {
            rows << r;
            continue;
        }
        for (qsizetype i = 0; i < r.windows.size(); ++i) {
            Row one = r;
            one.windows = {r.windows[i]};
            one.spot = r.windows[i]["id"_L1].toString();
            if (i) {
                one.key = r.windows[i]["id"_L1].toString();
                one.about.remove("count"_L1); // the number belongs to the app: once is enough
                one.about.remove("progress"_L1);
            }
            rows << one;
        }
    }

    m_still = still;
    m_attention = attention;
    if (m_held) {
        // a tile is in somebody's hand: what is on the icons changes, where they stand does not
        for (qsizetype i = 0; i < m_rows.size(); ++i) {
            const auto r = std::find_if(rows.cbegin(), rows.cend(), [&](const Row &r) { return r.key == m_rows[i].key; });
            if (r != rows.cend() && *r != m_rows[i]) {
                m_rows[i] = *r;
                Q_EMIT dataChanged(index(i), index(i));
            }
        }
        Q_EMIT stateChanged();
        return;
    }
    if (movable()) {
        settle(rows, pinned, known);
        QHash<QString, qsizetype> at;
        for (qsizetype i = 0; i < m_order.size(); ++i) {
            at[m_order[i].name] = i;
        }
        std::stable_sort(rows.begin(), rows.end(), [&](const Row &a, const Row &b) { return at.value(a.spot) < at.value(b.spot); });
    }
    if (m_toFront) {
        std::stable_partition(rows.begin(), rows.end(), [](const Row &r) { return r.windows.isEmpty(); });
    }

    // only what is different
    const auto before = m_rows.size();
    QSet<QString> want;
    for (const auto &r : std::as_const(rows)) {
        want << r.key;
    }
    for (qsizetype i = m_rows.size(); i-- > 0;) {
        if (!want.contains(m_rows[i].key)) {
            beginRemoveRows({}, i, i);
            m_rows.removeAt(i);
            endRemoveRows();
        }
    }
    for (qsizetype i = 0; i < rows.size(); ++i) {
        qsizetype at = i;
        while (at < m_rows.size() && m_rows[at].key != rows[i].key) {
            ++at;
        }
        if (at == m_rows.size()) {
            beginInsertRows({}, i, i);
            m_rows.insert(i, rows[i]);
            endInsertRows();
            continue;
        }
        if (at != i) {
            beginMoveRows({}, at, at, {}, i);
            m_rows.move(at, i);
            endMoveRows();
        }
        if (m_rows[i] != rows[i]) {
            m_rows[i] = rows[i];
            Q_EMIT dataChanged(index(i), index(i)); // QML compares each value: only what changed is drawn
        }
    }
    Q_EMIT stateChanged();
    if (before != m_rows.size()) {
        Q_EMIT countChanged();
    }
}

// Brings m_order up to date: new ones get a place, those that are gone lose theirs, and the pins stand among each other as in the settings.
// "pinned": the apps of the pins in the order of the settings, empty where there is none now
void Tasks::settle(const QList<Row> &rows, const QStringList &pinned, const QSet<QString> &known)
{
    const auto last = [&](const QString &app) {
        auto i = m_order.size();
        while (i-- > 0 && m_order[i].app != app) { }
        return i;
    };
    // a new pin stands behind the one before it in the settings
    qsizetype behind = -1;
    QStringList pins;
    for (const auto &app : pinned) {
        if (app.isEmpty()) {
            continue;
        }
        pins << app;
        if (last(app) < 0) {
            m_order.insert(behind + 1, Spot{app, app});
        }
        behind = last(app);
    }
    // a new window stands beside the others of its app, a new app at the end
    QSet<QString> there;
    for (const auto &s : std::as_const(m_order)) {
        there << s.name;
    }
    QHash<QString, bool> apart; // app: its windows stand apart
    for (const auto &r : rows) {
        apart[r.app] = r.spot != r.app;
        if (!there.contains(r.spot)) {
            there << r.spot;
            const auto i = last(r.app);
            m_order.insert(i < 0 ? m_order.size() : i + 1, Spot{r.spot, r.app});
        }
    }
    m_order.removeIf([&](const Spot &s) {
        const auto a = apart.constFind(s.app);
        return !known.contains(s.name) || (a != apart.cend() && *a == (s.name == s.app));
    });
    // the settings have another order than this one: it was changed there
    QStringList now;
    QHash<QString, QList<Spot>> of;
    for (const auto &s : std::as_const(m_order)) {
        if (pins.contains(s.app)) {
            if (!now.contains(s.app)) {
                now << s.app;
            }
            of[s.app] << s;
        }
    }
    if (now == pins) {
        return;
    }
    QList<Spot> right;
    for (const auto &app : std::as_const(pins)) {
        right << of.value(app);
    }
    for (auto &s : m_order) {
        if (pins.contains(s.app) && !right.isEmpty()) {
            s = right.takeFirst();
        }
    }
}

int Tasks::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_rows.size());
}

QHash<int, QByteArray> Tasks::roleNames() const
{
    return {{Key, "key"}, {App, "app"}, {Name, "name"}, {Icon, "icon"}, {Pinned, "pinned"}, {Windows, "windows"}, {Open, "open"}, {Active, "active"}, {Minimized, "minimized"},
            {Attention, "attention"}, {Badge, "badge"}, {Progress, "progress"}, {Sound, "sound"}, {Title, "title"}, {Starting, "starting"}};
}

QVariant Tasks::data(const QModelIndex &index, int role) const
{
    if (index.row() < 0 || index.row() >= m_rows.size()) {
        return {};
    }
    const Row &r = m_rows[index.row()];
    const auto any = [&](QLatin1StringView what) { return std::any_of(r.windows.begin(), r.windows.end(), [what](const auto &w) { return w.toObject()[what].toBool(); }); };
    const auto every = [&](QLatin1StringView what) { return !r.windows.isEmpty() && std::all_of(r.windows.begin(), r.windows.end(), [what](const auto &w) { return w.toObject()[what].toBool(); }); };
    switch (role) {
    case Key: return r.key;
    case App: return r.app;
    case Qt::DisplayRole:
    case Name: return r.about["name"_L1].toString();
    case Icon: return r.about["icon"_L1].toString();
    case Pinned: return r.about["pinned"_L1].toBool();
    case Windows: return r.windows.toVariantList();
    case Open: return int(r.windows.size());
    case Active: return any("active"_L1);
    case Minimized: return every("minimized"_L1);
    case Attention: return r.about["urgent"_L1].toBool() || any("attention"_L1);
    case Badge: return r.about["count"_L1].toInt(0);
    case Progress: return r.about["progress"_L1].toDouble(-1);
    case Sound: return any("muted"_L1) ? 2 : any("sound"_L1) ? 1 : 0;
    // one window: its title. Several, or none: the app
    case Title: return r.windows.size() == 1 && !r.windows[0]["title"_L1].toString().isEmpty() ? r.windows[0]["title"_L1].toString() : r.about["name"_L1].toString();
    case Starting: return r.starting;
    }
    return {};
}

QVariantMap Tasks::at(int row) const
{
    if (row < 0 || row >= m_rows.size()) {
        return {};
    }
    QVariantMap m = m_rows[row].about.toVariantMap();
    m[u"windows"_s] = m_rows[row].windows.toVariantList();
    m[u"key"_s] = m_rows[row].key;
    return m;
}

// ---- what a click does

void Tasks::tell(const QVariantList &what) const
{
    m_core->tell(QJsonArray::fromVariantList(what));
}

void Tasks::tellAll(int row, const QString &what, const QVariantList &more) const
{
    if (row < 0 || row >= m_rows.size()) {
        return;
    }
    QSet<int> programs;
    for (const auto &w : m_rows[row].windows) {
        // several windows can belong to one program: it is ended once
        if (what == "kill"_L1) {
            const int pid = w["pid"_L1].toInt();
            if (pid > 0 && programs.contains(pid)) {
                continue;
            }
            programs << pid;
        }
        QJsonArray line{what, w["id"_L1]};
        for (const auto &m : more) {
            line << QJsonValue::fromVariant(m);
        }
        m_core->tell(line);
    }
}

static void run(KIO::ApplicationLauncherJob *job)
{
    job->setUiDelegate(new KNotificationJobUiDelegate(KJobUiDelegate::AutoErrorHandlingEnabled));
    job->start();
}

void Tasks::launch(int row, const QList<QUrl> &files)
{
    if (row < 0 || row >= m_rows.size()) {
        return;
    }
    const QString app = m_rows[row].app, launcher = m_rows[row].about["launcher"_L1].toString();
    if (const auto s = serviceOf(m_rows[row])) {
        auto *job = new KIO::ApplicationLauncherJob(s);
        job->setUrls(files);
        run(job);
    } else if (const QUrl url(launcher); !url.scheme().isEmpty() && url.scheme() != "applications"_L1) {
        auto *job = new KIO::OpenUrlJob(url); // steam://rungameid/620
        job->setUiDelegate(new KNotificationJobUiDelegate(KJobUiDelegate::AutoErrorHandlingEnabled));
        job->start();
    } else {
        return;
    }
    if (m_rows[row].windows.isEmpty()) {
        m_core->starting(app);
    }
}

void Tasks::action(int row, const QString &id)
{
    if (row < 0 || row >= m_rows.size()) {
        return;
    }
    if (const auto s = serviceOf(m_rows[row])) {
        for (const auto &a : s->actions()) {
            if (a.name() == id) {
                run(new KIO::ApplicationLauncherJob(a));
                return;
            }
        }
    }
}

QString Tasks::window(int row, bool next) const
{
    if (row < 0 || row >= m_rows.size() || m_rows[row].windows.isEmpty()) {
        return {};
    }
    const auto &l = m_rows[row].windows;
    qsizetype best = 0;
    for (qsizetype i = 0; i < l.size(); ++i) {
        if (m_core->used.value(l[i]["id"_L1].toString()) > m_core->used.value(l[best]["id"_L1].toString())) {
            best = i;
        }
    }
    // the app is not in front: first the window that was used last
    if (next && l[best]["active"_L1].toBool()) {
        best = (best + 1) % l.size();
    }
    return l[best]["id"_L1].toString();
}

void Tasks::step(int row, int by, bool skipMinimized)
{
    QStringList ids;
    qsizetype now = -1;
    for (qsizetype i = 0; i < m_rows.size(); ++i) {
        if (row >= 0 && i != row) {
            continue;
        }
        for (const auto &w : m_rows[i].windows) {
            if (w["active"_L1].toBool()) {
                now = ids.size();
            } else if (skipMinimized && w["minimized"_L1].toBool()) {
                continue;
            }
            ids << w["id"_L1].toString();
        }
    }
    if (ids.isEmpty() || (ids.size() == 1 && now == 0)) {
        return;
    }
    const auto n = ids.size();
    const auto to = now < 0 ? (by > 0 ? 0 : n - 1) : (now + by % n + n) % n;
    m_core->tell({u"activate"_s, ids[to]});
}

void Tasks::key(int number)
{
    if (number == -1 || number == 1000) {
        step(-1, number < 0 ? -1 : 1, false);
        return;
    }
    if (number == -2 || number == 1001) {
        if (m_held) {
            return;
        }
        for (int i = 0; i < m_rows.size(); ++i) {
            if (data(index(i), Active).toBool()) {
                const int to = i + (number < 0 ? -1 : 1);
                if (to >= 0 && to < m_rows.size()) {
                    move(i, to);
                    moved();
                }
                return;
            }
        }
        return;
    }
    if (number < m_rows.size()) {
        Q_EMIT pressed(number);
    }
}

// ---- pinned apps and the order

void Tasks::pin(int row, bool on)
{
    if (row < 0 || row >= m_rows.size()) {
        return;
    }
    QStringList list = m_launchers;
    const Row &r = m_rows[row];
    list.removeIf([&](const QString &l) { return same(l, r); });
    if (on) {
        // where it stands now: behind the pinned app left of it
        qsizetype to = 0;
        for (int i = 0; i < row; ++i) {
            for (qsizetype k = 0; k < list.size(); ++k) {
                if (same(list[k], m_rows[i])) {
                    to = qMax(to, k + 1);
                }
            }
        }
        const QString own = r.about["launcher"_L1].toString();
        list.insert(to, own.isEmpty() ? launcherOf(r.app) : own);
    }
    edit(list);
}

bool Tasks::pinUrls(const QList<QUrl> &urls, int before)
{
    QStringList list = m_launchers, more;
    for (const auto &u : urls) {
        const QString path = u.toLocalFile();
        if (u.scheme() != "applications"_L1 && (path.isEmpty() || !KDesktopFile::isDesktopFile(path) || !KDesktopFile(path).hasApplicationType())) {
            return false;
        }
        more << launcherOf(idOf(u.toString()));
    }
    if (more.isEmpty()) {
        return false;
    }
    qsizetype to = list.size();
    if (before >= 0 && before < m_rows.size()) {
        for (qsizetype k = 0; k < list.size(); ++k) {
            if (same(list[k], m_rows[before])) {
                to = k;
            }
        }
    }
    for (const auto &m : std::as_const(more)) {
        bool there = false;
        for (const auto &l : std::as_const(list)) {
            there |= idOf(l) == idOf(m);
        }
        if (!there) {
            list.insert(to++, m);
        }
    }
    edit(list);
    return true;
}

bool Tasks::pinned(const QUrl &url) const
{
    const QString id = idOf(url.toString());
    return std::any_of(m_launchers.begin(), m_launchers.end(), [&](const QString &l) { return idOf(l) == id; });
}

void Tasks::unpinUrl(const QUrl &url)
{
    const QString id = idOf(url.toString());
    QStringList list = m_launchers;
    if (list.removeIf([&](const QString &l) { return idOf(l) == id; })) {
        edit(list);
    }
}

void Tasks::hold()
{
    m_held = true;
    if (!m_grip && m_item && m_item->window()) {
        m_grip = m_item->window();
        m_grip->installEventFilter(this);
    }
}

// An app that starts takes the keyboard from Plasma, and then Qt Quick takes the mouse from everything that is being dragged. The window still hears
// of it as long as the button is down: from here on the taskbar goes by that
bool Tasks::holdOn()
{
    m_loose = m_grip && (QGuiApplication::mouseButtons() & Qt::LeftButton);
    return m_loose;
}

bool Tasks::eventFilter(QObject *o, QEvent *e)
{
    if (m_loose && o == m_grip) {
        switch (e->type()) {
        case QEvent::MouseMove:
            if (const auto *m = static_cast<QMouseEvent *>(e); m->buttons() & Qt::LeftButton) {
                Q_EMIT handMoved(m->scenePosition());
            } else {
                Q_EMIT handOpened();
            }
            break;
        case QEvent::MouseButtonRelease:
            if (static_cast<QMouseEvent *>(e)->button() == Qt::LeftButton) {
                Q_EMIT handOpened();
            }
            break;
        case QEvent::MouseButtonPress:
            Q_EMIT handShaken();
            return true; // no menu
        case QEvent::Leave:
        case QEvent::Hide:
            Q_EMIT handOpened();
            break;
        default:
            break;
        }
    }
    return QAbstractListModel::eventFilter(o, e);
}

void Tasks::letGo()
{
    if (m_grip) {
        m_grip->removeEventFilter(this);
    }
    m_grip = nullptr;
    m_loose = false;
}

void Tasks::move(int from, int to)
{
    if (!movable() || from < 0 || to < 0 || from >= m_rows.size() || to >= m_rows.size()) {
        return;
    }
    if (m_toFront) {
        // those without a window stand in front of the others: each stays on its side
        for (const int by = to > from ? 1 : -1; from != to && m_rows[to].windows.isEmpty() != m_rows[from].windows.isEmpty(); to -= by) { }
    }
    if (from == to) {
        return;
    }
    m_held = m_moved = true;
    beginMoveRows({}, from, from, {}, to > from ? to + 1 : to);
    m_rows.move(from, to);
    endMoveRows();
}

void Tasks::moved()
{
    letGo();
    if (!m_held) {
        return;
    }
    m_held = false;
    if (!m_moved) {
        build(); // what came meanwhile
        return;
    }
    m_moved = false;
    // those that are seen share the places they had among them; the others (on another desktop) stay where they are
    QSet<QString> seen;
    QHash<QString, QString> own; // app: its pin in KDE's words
    for (const auto &r : std::as_const(m_rows)) {
        seen << r.spot;
        own[r.app] = r.about["launcher"_L1].toString();
    }
    qsizetype next = 0;
    for (auto &s : m_order) {
        if (next < m_rows.size() && seen.contains(s.name)) {
            const Row &r = m_rows[next++];
            s = {r.spot, r.app};
        }
    }
    QStringList apps, pins;
    for (const auto &s : std::as_const(m_order)) {
        if (apps.contains(s.app)) {
            continue;
        }
        apps << s.app;
        for (const auto &l : std::as_const(m_launchers)) {
            if (!pins.contains(l) && (idOf(l) == s.app || (!own.value(s.app).isEmpty() && l.section(u'\n', -1) == own.value(s.app)))) {
                pins << l;
            }
        }
    }
    // the same with the pins: one whose app is not installed now stays where it is
    QStringList list = m_launchers;
    for (qsizetype i = 0, k = 0; i < list.size() && k < pins.size(); ++i) {
        if (pins.contains(m_launchers[i])) {
            list[i] = pins[k++];
        }
    }
    m_core->tell({u"order"_s, QJsonArray::fromStringList(apps)}); // for a taskbar that is added later
    if (list != m_launchers) {
        edit(list);
    }
    build();
}

void Tasks::unmoved()
{
    letGo();
    m_held = m_moved = false;
    build();
}

// ---- the desktop around it

void Tasks::showIn(QQuickItem *item)
{
    m_item = item;
    connect(item, &QQuickItem::windowChanged, this, &Tasks::look);
    look();
}

void Tasks::look()
{
    auto *w = m_item ? m_item->window() : nullptr;
    if (w) {
        connect(w, &QWindow::screenChanged, this, &Tasks::look, Qt::UniqueConnection);
    }
    const QString name = w && w->screen() ? w->screen()->name() : QString();
    if (name != m_screen) {
        m_screen = name;
        Q_EMIT screenNameChanged();
        m_later.start();
    }
}

void Tasks::place(int row, QQuickItem *item)
{
    if (row < 0 || row >= m_rows.size() || !item || !item->window()) {
        return;
    }
    const QRect at = item->mapRectToScene(QRectF(0, 0, item->width(), item->height())).toRect();
    for (const auto &w : m_rows[row].windows) {
        // with a taskbar on every monitor a window goes to the one on its own
        if (m_core->bars.size() < 2 || m_onlyScreen || w["screen"_L1].toString() == m_screen) {
            Place::set(w["id"_L1].toString(), item->window(), at);
        }
    }
}

void Tasks::highlight(const QStringList &windows) const
{
    auto m = QDBusMessage::createMethodCall(u"org.kde.KWin.HighlightWindow"_s, u"/org/kde/KWin/HighlightWindow"_s, u"org.kde.KWin.HighlightWindow"_s, u"highlightWindows"_s);
    m << windows;
    QDBusConnection::sessionBus().call(m, QDBus::NoBlock);
}

bool Tasks::showWindows(int row) const
{
    const auto bus = QDBusConnection::sessionBus();
    if (row < 0 || row >= m_rows.size() || !bus.interface() || !bus.interface()->isServiceRegistered(u"org.kde.KWin.Effect.WindowView1"_s)) {
        return false;
    }
    QStringList ids;
    for (const auto &w : m_rows[row].windows) {
        ids << w["id"_L1].toString();
    }
    auto m = QDBusMessage::createMethodCall(u"org.kde.KWin.Effect.WindowView1"_s, u"/org/kde/KWin/Effect/WindowView1"_s, u"org.kde.KWin.Effect.WindowView1"_s, u"activate"_s);
    m << ids;
    bus.call(m, QDBus::NoBlock);
    return true;
}

QUrl Tasks::file(int row) const
{
    if (row < 0 || row >= m_rows.size()) {
        return {};
    }
    const auto s = serviceOf(m_rows[row]);
    if (!s || s->entryPath().isEmpty()) {
        return {};
    }
    const QString path = s->entryPath();
    return QUrl::fromLocalFile(path.startsWith(u'/') ? path : QStandardPaths::locate(QStandardPaths::ApplicationsLocation, path));
}

void Tasks::settings() const
{
    QProcess::startDetached(u"systemsettings"_s, {u"kcm_floppaos_taskbar"_s});
}

void Tasks::ownMenu(QObject *configure, QObject *add, const QList<QObject *> &others) const
{
    if (auto *a = qobject_cast<QAction *>(configure)) {
        if (!a->property("floppaos").toBool()) {
            a->setProperty("floppaos", true);
            disconnect(a, &QAction::triggered, nullptr, nullptr);
            // it belongs to the taskbar, which can live longer than this list
            connect(a, &QAction::triggered, a, [] { QProcess::startDetached(u"systemsettings"_s, {u"kcm_floppaos_taskbar"_s}); });
        }
        // Plasma writes its own words again now and then
        a->setText(u"Taskbar settings"_s);
        a->setIcon(QIcon::fromTheme(u"floppaos-taskbar"_s, QIcon::fromTheme(u"configure"_s)));
    }
    if (auto *a = qobject_cast<QAction *>(add)) {
        a->setVisible(false);
    }
    // "Show Alternatives" of each part: KDE's parts in the place of ours
    for (QObject *o : others) {
        if (auto *a = qobject_cast<QAction *>(o)) {
            a->setEnabled(false);
        }
    }
}

void Tasks::useOld() const
{
    // it starts the taskbar anew itself
    QProcess::startDetached(u"/usr/lib/floppaos/desktop-switch"_s, {u"back"_s, u"tasks"_s});
}
