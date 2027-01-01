// SPDX-License-Identifier: GPL-3.0-or-later
// What opens over the signs of Floppa Shell (../core). The shell starts this when a panel is wanted and says one line of JSON each:
//   {"open": NAME, "screen": MONITOR, "x": where the middle of the sign is, "conf": settings}   {"shut": true}   {"popups": true or false}
// and hears {"gone": NAME} when a panel closed by itself. With nothing to show for a minute it ends, so Qt needs no memory then.
#include <LayerShellQt/Window>
#include <QApplication>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QKeyEvent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickStyle>
#include <QQuickView>
#include <QScreen>
#include <QSocketNotifier>
#include <QTimer>
#include <cerrno>
#include <cstdio>
#include <memory>
#include <unistd.h>

using namespace Qt::StringLiterals;
using LayerShellQt::Window;

constexpr int Edge = 6; // room between a panel, the taskbar and the edge of the monitor

static void say(const QJsonObject &o)
{
    const QByteArray l = QJsonDocument(o).toJson(QJsonDocument::Compact) + '\n';
    std::fwrite(l.constData(), 1, size_t(l.size()), stdout);
    std::fflush(stdout);
}

class View : public QQuickView
{
    Q_OBJECT
public:
    View(QQmlEngine *engine, QScreen *screen, const QString &name, bool keys)
        : QQuickView(engine, nullptr)
    {
        setScreen(screen);
        setFlags(Qt::FramelessWindowHint);
        setColor(Qt::transparent);
        setResizeMode(SizeRootObjectToView);
        auto *l = Window::get(this);
        l->setScope(name);
        l->setLayer(Window::LayerOverlay);
        l->setKeyboardInteractivity(keys ? Window::KeyboardInteractivityExclusive : Window::KeyboardInteractivityNone);
        l->setExclusiveZone(0); // above the taskbar, not over it
    }
Q_SIGNALS:
    void escaped();

protected:
    void keyPressEvent(QKeyEvent *e) override
    {
        QQuickView::keyPressEvent(e);
        if (!e->isAccepted() && e->key() == Qt::Key_Escape) {
            Q_EMIT escaped();
        }
    }
};

class Panels : public QObject
{
    Q_OBJECT
public:
    Panels()
        : m_in(STDIN_FILENO, QSocketNotifier::Read)
    {
        m_end.setSingleShot(true);
        m_end.setInterval(qEnvironmentVariableIntValue("FLOPPAOS_PANELS_STAY") > 0 ? qEnvironmentVariableIntValue("FLOPPAOS_PANELS_STAY") : 60000);
        connect(&m_end, &QTimer::timeout, qApp, &QCoreApplication::quit);
        connect(&m_in, &QSocketNotifier::activated, this, &Panels::read);
        m_end.start();
    }

private:
    void read()
    {
        char b[8192];
        const auto n = ::read(STDIN_FILENO, b, sizeof b);
        if (n < 0 && (errno == EINTR || errno == EAGAIN)) {
            return;
        }
        if (n <= 0) { // the shell ended
            m_in.setEnabled(false);
            QCoreApplication::quit();
            return;
        }
        m_rest.append(b, n);
        for (qsizetype end; (end = m_rest.indexOf('\n')) >= 0; m_rest.remove(0, end + 1)) {
            const QJsonObject o = QJsonDocument::fromJson(m_rest.first(end)).object();
            if (o.contains("open"_L1)) {
                open(o);
            } else if (o.contains("shut"_L1)) {
                shut(false);
            } else if (o.contains("popups"_L1)) {
                popups(o["popups"_L1].toBool());
            }
        }
    }

    std::unique_ptr<View> make(const QString &file, QScreen *screen, const QString &scope, bool keys, const QVariantMap &with)
    {
        auto v = std::make_unique<View>(&m_engine, screen, scope, keys);
        v->setInitialProperties(with);
        v->setSource(QUrl(u"qrc:/qml/"_s + file + u".qml"_s));
        if (v->status() == QQuickView::Error || !v->rootObject()) {
            for (const auto &e : v->errors()) {
                qWarning("%s", qPrintable(e.toString()));
            }
            return {};
        }
        return v;
    }

    void open(const QJsonObject &o)
    {
        shut(false);
        const QString name = o["open"_L1].toString();
        QScreen *screen = QGuiApplication::primaryScreen();
        for (QScreen *s : QGuiApplication::screens()) {
            if (s->name() == o["screen"_L1].toString()) {
                screen = s;
            }
        }
        m_name = name;
        m_x = o["x"_L1].toDouble();
        QString file = name;
        file[0] = file[0].toUpper();
        m_panel = make(file, screen, u"floppaos-panel"_s, true, {{u"conf"_s, o["conf"_L1].toObject().toVariantMap()}});
        if (!m_panel) {
            return shut(true);
        }
        auto *root = m_panel->rootObject();
        connect(root, SIGNAL(done()), this, SLOT(done()));
        connect(m_panel.get(), &View::escaped, this, &Panels::done);
        connect(root, &QQuickItem::implicitWidthChanged, this, &Panels::place);
        connect(root, &QQuickItem::implicitHeightChanged, this, &Panels::place);
        place();
        m_panel->show();
        root->forceActiveFocus();
        m_end.stop();
    }

    void popups(bool on)
    {
        if (on == bool(m_popups)) {
            return;
        }
        if (on) {
            m_end.stop();
            m_popups = make(u"Messages"_s, QGuiApplication::primaryScreen(), u"notification"_s, false, {});
            if (m_popups) {
                auto *root = m_popups->rootObject();
                auto *l = Window::get(m_popups.get());
                const auto sit = [this, root, l] {
                    const int place = root->property("place").toInt(); // as in System Settings: 0 next to the bell, 1 to 3 above, 4 to 6 below
                    const int side = place ? (place - 1) % 3 : 2;
                    Window::Anchors a = place && place < 4 ? Window::AnchorTop : Window::AnchorBottom;
                    a |= side == 0 ? Window::AnchorLeft : side == 2 ? Window::AnchorRight : Window::AnchorNone;
                    l->setAnchors(a);
                    l->setMargins({12, 12, 12, 12});
                    m_popups->resize(qMax(1, qCeil(root->implicitWidth())), qMax(1, qCeil(root->implicitHeight())));
                };
                connect(root, &QQuickItem::implicitWidthChanged, this, sit);
                connect(root, &QQuickItem::implicitHeightChanged, this, sit);
                connect(root, SIGNAL(placeChanged()), root, SIGNAL(implicitHeightChanged()));
                connect(root, SIGNAL(wantsKeys()), this, SLOT(typing()));
                sit();
                m_popups->show();
            }
        } else {
            m_popups.release()->deleteLater();
            rest();
        }
    }

    void shut(bool tell)
    {
        if (m_panel) {
            m_panel->rootObject()->setProperty("open", false); // it says to its core that nobody looks any more
            m_panel->hide();
            m_panel.release()->deleteLater();
        }
        if (tell && !m_name.isEmpty()) {
            say({{u"gone"_s, m_name}});
        }
        m_name.clear();
        rest();
    }
    void rest()
    {
        if (!m_panel && !m_popups) {
            m_end.start();
        }
    }

private Q_SLOTS:
    void done() { QMetaObject::invokeMethod(this, [this] { shut(true); }, Qt::QueuedConnection); }
    void typing()
    {
        if (m_popups) {
            Window::get(m_popups.get())->setKeyboardInteractivity(Window::KeyboardInteractivityOnDemand);
            m_popups->requestActivate();
        }
    }
    void place()
    {
        if (!m_panel) {
            return;
        }
        const auto *root = m_panel->rootObject();
        const QSize room = m_panel->screen()->size();
        const int w = qBound(1, qCeil(root->implicitWidth()), room.width() - 2 * Edge), h = qBound(1, qCeil(root->implicitHeight()), room.height() - 54 - 2 * Edge);
        auto *l = Window::get(m_panel.get());
        l->setAnchors({Window::AnchorBottom, Window::AnchorLeft});
        l->setMargins({qBound(Edge, int(m_x - w / 2.0), qMax(Edge, room.width() - w - Edge)), 0, 0, Edge});
        m_panel->resize(w, h);
    }

private:
    QQmlEngine m_engine;
    QSocketNotifier m_in;
    QByteArray m_rest;
    QTimer m_end;
    std::unique_ptr<View> m_panel, m_popups;
    QString m_name;
    double m_x = 0;
};

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    QGuiApplication::setDesktopFileName(u"org.floppaos.shell"_s);
    QGuiApplication::setQuitOnLastWindowClosed(false);
    QQuickStyle::setStyle(u"Basic"_s);
    Panels p;
    return app.exec();
}

#include "main.moc"
