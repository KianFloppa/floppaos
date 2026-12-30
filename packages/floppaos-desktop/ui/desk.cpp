// SPDX-License-Identifier: GPL-3.0-or-later
#include "desk.h"
#include <KConfigGroup>
#include <KFileItem>
#include <KIO/Global>
#include <KIO/PreviewJob>
#include <KSharedConfig>
#include <Plasma/Containment>
#include <Plasma/Corona>
#include <QLocale>
#include <QMimeDatabase>
#include <QPainter>

using namespace Qt::StringLiterals;

Desk::Desk(QObject *parent)
    : QAbstractListModel(parent)
    , m_core(DeskCore::get())
{
    static int views = 0;
    m_view = ++views;
    connect(m_core.get(), &DeskCore::said, this, &Desk::heard);
    connect(m_core.get(), &DeskCore::started, this, [this] {
        m_fresh = true;
        send();
    });
    const auto broken = [] { qWarning("floppaos-part-broken: desktop"); };
    connect(m_core.get(), &DeskCore::gaveUp, this, broken);
    if (m_core->broken) {
        broken();
    }
    // several settings change together, and the size of the desktop in small steps while the taskbar comes
    m_send.setSingleShot(true);
    m_send.setInterval(0);
    connect(&m_send, &QTimer::timeout, this, &Desk::send);
}

Desk::~Desk()
{
    m_core->tell({u"gone"_s, m_view});
    if (m_preview) {
        m_preview->kill();
    }
}

QHash<int, QByteArray> Desk::roleNames() const
{
    return {{Key, "key"}, {Name, "name"}, {Title, "title"}, {Icon, "sign"}, {Dir, "dir"}, {Link, "link"}, {Broken, "broken"}, {Odd, "odd"}, {Col, "col"}, {Row, "row"}, {Selected, "selected"}, {Cut, "cut"}, {Preview, "preview"}, {Tip, "tip"}};
}

QVariant Desk::data(const QModelIndex &i, int role) const
{
    const Thing *t = at(i.row());
    if (!t) {
        return {};
    }
    switch (role) {
    case Key: return t->key;
    case Name: return t->name;
    case Title: return t->title.isEmpty() ? t->name : t->title;
    case Icon: return t->icon;
    case Dir: return t->dir;
    case Link: return t->link;
    case Broken: return t->broken;
    case Odd: return t->odd;
    case Col: return t->col;
    case Row: return t->row;
    case Selected: return t->selected;
    case Cut: return t->cut;
    case Preview: return t->preview.isNull() ? QVariant() : QVariant::fromValue(t->preview);
    case Tip: {
        QStringList l{t->name, t->broken ? u"A link to something that is gone"_s : t->dir ? u"Folder"_s : QMimeDatabase().mimeTypeForFile(t->name, QMimeDatabase::MatchExtension).comment()};
        if (!t->dir && !t->broken) {
            l << QLocale().formattedDataSize(t->size);
        }
        return QString(l.join(u'\n') + u'\n' + QLocale().toString(QDateTime::fromSecsSinceEpoch(t->time), QLocale::ShortFormat));
    }
    }
    return {};
}

void Desk::changed(int n, const QList<int> &roles)
{
    Q_EMIT dataChanged(index(n), index(n), roles);
}

// ---- settings and places

void Desk::setPlace(QObject *place)
{
    m_place = place;
    m_send.start();
}

void Desk::setWant(const QVariantMap &w)
{
    if (m_want != w) {
        m_want = w;
        m_send.start();
        Q_EMIT wantChanged();
    }
}

static KConfigGroup screens(Plasma::Applet *a)
{
    auto c = qobject_cast<Plasma::Containment *>(a);
    c = c ? c : a ? a->containment() : nullptr;
    return c && c->corona() ? c->corona()->config()->group(u"ScreenMapping"_s) : KConfigGroup();
}

void Desk::send()
{
    if (m_want.value(u"cols"_s).toInt() < 1 || !m_place) {
        return; // the desktop has no size yet
    }
    QJsonObject o = QJsonObject::fromVariantMap(m_want);
    if (m_fresh) {
        if (auto a = qobject_cast<Plasma::Applet *>(m_place)) {
            const KConfigGroup g = a->config().group(u"General"_s);
            o[u"positions"_s] = g.readEntry("positions", QString());
            o[u"last"_s] = g.readEntry("lastResolution", QString());
            const KConfigGroup s = screens(a);
            if (s.isValid()) {
                m_core->tell({u"screens"_s, QJsonArray::fromStringList(s.readEntry("screenMapping", QStringList())), QJsonArray::fromStringList(s.readEntry("itemsOnDisabledScreens", QStringList()))});
            }
        }
        o[u"fresh"_s] = true;
        m_fresh = false;
    }
    m_core->tell({u"view"_s, m_view, o});
}

void Desk::heard(const QJsonObject &o)
{
    const QString type = o["type"_L1].toString();
    const bool mine = o["view"_L1].toInt() == m_view;
    auto a = qobject_cast<Plasma::Applet *>(m_place);
    if (type == "items"_L1 && mine) {
        items(o);
    } else if (type == "keep"_L1 && mine && a) {
        // the same words as KDE's desktop: whichever of the two is there finds the places
        KConfigGroup g = a->config().group(u"General"_s);
        g.writeEntry("positions", o["positions"_L1].toString());
        g.writeEntry("lastResolution", o["last"_L1].toString());
        Q_EMIT a->configNeedsSaving();
    } else if (type == "screens"_L1 && a) {
        KConfigGroup g = screens(a);
        if (g.isValid()) {
            g.writeEntry("screenMapping", o["list"_L1].toVariant().toStringList());
            g.deleteEntry("itemsOnDisabledScreens"); // they are in the other list now
            Q_EMIT a->configNeedsSaving();
        }
    } else if (type == "sort"_L1 && mine) {
        m_want[u"sort"_s] = 0;
        Q_EMIT setting(u"sortMode"_s, 0);
    } else if (type == "wrong"_L1 && mine) {
        if (o["elsewhere"_L1].toBool()) {
            qWarning("floppaos-part-broken: desktop (a folder that is not on this PC)");
        }
        say(o["text"_L1].toString());
    }
}

void Desk::say(const QString &wrong)
{
    m_wrong = wrong;
    Q_EMIT wrongChanged();
}

// ---- the list

void Desk::items(const QJsonObject &o)
{
    m_path = o["path"_L1].toString();
    m_there = o["there"_L1].toBool();
    QHash<QString, Thing> next;
    QStringList order;
    for (const auto &v : o["items"_L1].toArray()) {
        const QJsonObject i = v.toObject();
        Thing t;
        t.key = i["key"_L1].toString(), t.name = i["name"_L1].toString(), t.title = i["title"_L1].toString(), t.icon = i["icon"_L1].toString(), t.kind = i["kind"_L1].toString(), t.url = i["url"_L1].toString();
        t.odd = i["odd"_L1].toBool(), t.dir = i["dir"_L1].toBool(), t.link = i["link"_L1].toBool(), t.broken = i["broken"_L1].toBool();
        t.size = i["size"_L1].toInteger(), t.time = i["time"_L1].toInteger(), t.col = i["col"_L1].toInt(), t.row = i["row"_L1].toInt();
        order << t.key;
        next.insert(t.key, t);
    }
    const auto sign = [this](const Thing &t) {
        return !t.icon.isEmpty() ? t.icon : t.broken ? u"emblem-unreadable"_s : t.odd ? u"unknown"_s : KIO::iconNameForUrl(urlOf(t));
    };
    const int before = m_all.size();
    bool selection = false;
    for (int n = m_all.size() - 1; n >= 0; --n) {
        if (!next.contains(m_all[n].key)) {
            selection |= m_all[n].selected;
            beginRemoveRows({}, n, n);
            m_all.removeAt(n);
            endRemoveRows();
        }
    }
    QHash<QString, int> have;
    for (int n = 0; n < m_all.size(); ++n) {
        have.insert(m_all[n].key, n);
    }
    // what is there only changes what is different about it: nothing blinks, and what is selected stays so
    QList<Thing> fresh;
    for (const QString &k : std::as_const(order)) {
        Thing t = next[k];
        const int n = have.value(k, -1);
        if (n < 0) {
            t.icon = sign(t);
            fresh << t;
            continue;
        }
        Thing &old = m_all[n];
        if (old.col != t.col || old.row != t.row) {
            old.col = t.col, old.row = t.row;
            changed(n, {Col, Row});
        }
        if (old.size != t.size || old.time != t.time || old.title != t.title || old.dir != t.dir || old.broken != t.broken || old.link != t.link || (!t.icon.isEmpty() && old.icon != t.icon)) {
            t.icon = sign(t);
            t.selected = old.selected, t.cut = old.cut;
            t.preview = old.preview; // until the new one is there
            old = t;
            changed(n);
        }
    }
    if (!fresh.isEmpty()) {
        beginInsertRows({}, m_all.size(), m_all.size() + fresh.size() - 1);
        m_all << fresh;
        endInsertRows();
    }
    if (m_cols != o["cols"_L1].toInt() || m_rows != o["rows"_L1].toInt()) {
        m_cols = o["cols"_L1].toInt(), m_rows = o["rows"_L1].toInt();
        Q_EMIT sizeChanged();
    }
    if (before != m_all.size() || !fresh.isEmpty()) {
        Q_EMIT countChanged();
    }
    if (selection) {
        Q_EMIT selectionChanged();
    }
    if (!m_rename.isEmpty()) {
        for (int n = 0; n < m_all.size(); ++n) {
            if (m_all[n].key == m_rename) {
                m_rename.clear();
                select({n});
                Q_EMIT renameWanted(n);
                break;
            }
        }
    }
    previews();
}

/// The icon fills its square with a picture: a wide one gets empty room above and below, or it would be squeezed
static QImage square(const QPixmap &p)
{
    const int side = std::max(p.width(), p.height());
    if (p.width() == p.height()) {
        return p.toImage();
    }
    QImage i(side, side, QImage::Format_ARGB32_Premultiplied);
    i.fill(Qt::transparent);
    QImage from = p.toImage();
    from.setDevicePixelRatio(1);
    QPainter(&i).drawImage((side - from.width()) / 2, (side - from.height()) / 2, from);
    return i;
}

void Desk::previews()
{
    const int size = m_want.value(u"previews"_s).toBool() ? m_want.value(u"iconSize"_s).toInt() : 0;
    if (!size) {
        if (m_preview) {
            m_preview->kill();
        }
        for (int n = 0; n < m_all.size(); ++n) {
            m_all[n].asked = false;
            if (!m_all[n].preview.isNull()) {
                m_all[n].preview = {};
                changed(n, {Preview});
            }
        }
        return;
    }
    if (m_preview) {
        return; // one after the other; it looks again when it is done
    }
    KFileItemList l;
    for (Thing &t : m_all) {
        if (!t.asked && !t.odd && !t.broken && !t.dir && t.kind.isEmpty() && l.size() < 200) {
            t.asked = true;
            KFileItem f(urlOf(t));
            f.setDelayedMimeTypes(true);
            l << f;
        }
    }
    if (l.isEmpty()) {
        return;
    }
    const QStringList chosen = m_want.value(u"previewPlugins"_s).toStringList(), all = KIO::PreviewJob::defaultPlugins();
    m_preview = KIO::filePreview(l, QSize(size, size), chosen.isEmpty() || chosen == QStringList{QString()} ? &all : &chosen);
    m_preview->setDevicePixelRatio(m_want.value(u"scale"_s, 1.0).toReal());
    m_preview->setUiDelegate(nullptr);
    connect(m_preview, &KIO::PreviewJob::gotPreview, this, [this](const KFileItem &f, const QPixmap &p) {
        for (int n = 0; n < m_all.size(); ++n) {
            if (urlOf(m_all[n]) == f.url()) {
                m_all[n].preview = square(p);
                changed(n, {Preview});
                break;
            }
        }
    });
    connect(m_preview, &KJob::result, this, [this] {
        m_preview = nullptr;
        previews();
    });
    m_preview->start();
}

QUrl Desk::urlOf(const Thing &t) const { return QUrl::fromLocalFile(m_path + u'/' + t.name); }

/// Where something goes that is dropped on it: a link to a place, or itself
QUrl Desk::targetOf(const Thing &t) const { return t.kind == "Link"_L1 && !t.url.isEmpty() ? QUrl::fromUserInput(t.url) : urlOf(t); }

int Desk::indexAt(int col, int row) const
{
    for (int n = 0; n < m_all.size(); ++n) {
        if (m_all[n].col == col && m_all[n].row == row) {
            return n;
        }
    }
    return -1;
}

int Desk::find(const QString &begin, int from) const
{
    for (int k = 0; k < m_all.size(); ++k) {
        const int n = (std::max(from, 0) + k) % m_all.size();
        if (data(index(n), Title).toString().startsWith(begin, Qt::CaseInsensitive)) {
            return n;
        }
    }
    return -1;
}

int Desk::chosen() const
{
    return std::count_if(m_all.begin(), m_all.end(), [](const Thing &t) { return t.selected; });
}

void Desk::select(const QList<int> &rows, bool too)
{
    const QSet<int> want(rows.begin(), rows.end());
    bool other = false;
    for (int n = 0; n < m_all.size(); ++n) {
        const bool on = want.contains(n) || (too && m_all[n].selected);
        if (m_all[n].selected != on) {
            m_all[n].selected = on;
            changed(n, {Selected});
            other = true;
        }
    }
    if (other) {
        Q_EMIT selectionChanged();
    }
}

void Desk::toggle(int n)
{
    if (at(n)) {
        m_all[n].selected = !m_all[n].selected;
        changed(n, {Selected});
        Q_EMIT selectionChanged();
    }
}

void Desk::selectAll()
{
    QList<int> l(m_all.size());
    std::iota(l.begin(), l.end(), 0);
    select(l);
}

QStringList Desk::selectedKeys() const
{
    QStringList l;
    for (const Thing &t : m_all) {
        if (t.selected) {
            l << t.key;
        }
    }
    return l;
}

void Desk::again()
{
    for (Thing &t : m_all) {
        t.asked = false;
    }
    m_core->tell({u"again"_s});
}

void Desk::take(const QStringList &keys, QPoint cell) { m_core->tell({u"take"_s, m_view, QJsonArray::fromStringList(keys), cell.x(), cell.y()}); }

void Desk::moveBy(const QStringList &keys, int cols, int rows)
{
    QJsonArray l;
    for (const Thing &t : std::as_const(m_all)) {
        if (keys.contains(t.key) && (cols || rows)) {
            l << QJsonArray{t.key, t.col + cols, t.row + rows};
        }
    }
    if (!l.isEmpty()) {
        m_core->tell({u"move"_s, m_view, l});
    }
}
