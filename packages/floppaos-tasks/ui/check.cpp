// SPDX-License-Identifier: GPL-3.0-or-later
// Can our taskbar be loaded? tasks-check: 0 when every part of it is there and fits the Qt and the KDE parts of today. No screen, no core, no files are changed.
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlEngine>
#include <cstdio>

int main(int argc, char **argv)
{
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qputenv("FLOPPAOS_TASKS", "/bin/true");
    qputenv("FLOPPAOS_TASKS_NO_KEYS", "1");
    QGuiApplication app(argc, argv);
    QQmlEngine engine;
    int bad = 0;
    const auto look = [&](QQmlComponent &c, const char *what) {
        if (c.isError()) {
            fprintf(stderr, "%s: %s\n", what, qPrintable(c.errorString()));
            bad = 1;
        }
    };
    QQmlComponent c(&engine);
    c.setData("import org.floppaos.tasks\nTasks { }", QUrl(QStringLiteral("check")));
    look(c, "Tasks");
    for (const char *part : {"Bar", "Preview"}) {
        QQmlComponent p(&engine);
        p.loadFromModule("org.floppaos.tasks", part);
        look(p, part);
    }
    // the part of the taskbar itself, when it is named
    for (int i = 1; i < argc; ++i) {
        QQmlComponent p(&engine, QUrl::fromLocalFile(QString::fromLocal8Bit(argv[i])));
        look(p, argv[i]);
    }
    return bad;
}
