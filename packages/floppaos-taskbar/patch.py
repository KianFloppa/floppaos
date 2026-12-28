#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""Adds "Kill" under "Close" to the menu of KDE's taskbar: patch.py <folder applets/taskmanager>. Stops when KDE changed the places."""
import sys
from pathlib import Path

here = Path(sys.argv[1])


def swap(name, old, new):
    text = (here / name).read_text()
    assert text.count(old) == 1, f"KDE's taskbar changed: {name}: {old}"
    (here / name).write_text(text.replace(old, new))


swap("backend.h", "    Q_INVOKABLE qint64 parentPid(qint64 pid) const;\n", """    Q_INVOKABLE qint64 parentPid(qint64 pid) const;

    // FloppaOS: ends a program at once, without asking it
    Q_INVOKABLE void killApp(qint64 pid) const;
""")
swap("backend.cpp", "#include <mutex>\n", "#include <mutex>\n\n#include <signal.h>\n#include <unistd.h>\n")
swap("backend.cpp", "#include \"moc_backend.cpp\"", """void Backend::killApp(qint64 pid) const
{
    // never the desktop itself, and nothing when the window did not say whose it is
    if (pid > 1 && pid != getpid()) {
        ::kill(pid_t(pid), SIGKILL);
    }
}

#include "moc_backend.cpp\"""")
swap("qml/ContextMenu.qml", """            tasksModel.requestClose(menu.modelIndex);
        }
    }
}
""", """            tasksModel.requestClose(menu.modelIndex);
        }
    }

    // FloppaOS: for an app that hangs. What is not saved is lost
    PlasmaExtras.MenuItem {
        id: killItem
        visible: closeWindowItem.visible
        enabled: menu.visualParent && menu.get(TaskManager.AbstractTasksModel.AppPid) > 1

        text: "&Kill"
        icon: "process-stop"

        onClicked: {
            // several windows in one icon can belong to several programs
            const row = menu.modelIndex.row, pids = [menu.get(TaskManager.AbstractTasksModel.AppPid)];
            if (menu.get(TaskManager.AbstractTasksModel.IsGroupParent)) {
                for (let i = 0; i < tasksModel.rowCount(menu.modelIndex); ++i) {
                    pids.push(tasksModel.data(tasksModel.makeModelIndex(row, i), TaskManager.AbstractTasksModel.AppPid));
                }
            }
            for (const pid of new Set(pids)) {
                menu.backend.killApp(pid);
            }
        }
    }
}
""")
