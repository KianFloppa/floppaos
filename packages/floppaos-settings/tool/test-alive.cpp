// Test of alive.h, as a real PC has it: g++ -std=c++20 test-alive.cpp && ./a.out. With -DWITH_QT also how Qt reads that file.
// SPDX-License-Identifier: GPL-2.0-or-later
#include "alive.h"
#include <cstdio>
#include <sys/wait.h>
#ifdef WITH_QT
#include <QFile>
#endif
int main()
{
    const auto start = [](const char *name) {
        const pid_t p = fork();
        if (p == 0) {
            execl("/bin/sh", "sh", "-c", "sleep 3; true", name, nullptr);
            _exit(1);
        }
        usleep(300000);
        return p;
    };
    const pid_t ours = start("floppaos-page"), other = start("other");
    const bool runs = workRuns(ours), notOurs = !workRuns(other), root = workRuns(1) == false;
#ifdef WITH_QT
    QFile f(QStringLiteral("/proc/%1/cmdline").arg(ours));
    const bool opened = f.open(QIODevice::ReadOnly);
    std::printf("Qt %s: opened %d, reads %lld bytes\n", qVersion(), opened, (long long)f.readAll().size());
#endif
    kill(ours, SIGKILL);
    usleep(100000);
    const bool zombie = !workRuns(ours);
    waitpid(ours, nullptr, 0);
    const bool gone = !workRuns(ours);
    std::printf("runs %d, another program %d, no number %d, killed %d, gone %d\n", runs, notOurs, root, zombie, gone);
    return runs && notOurs && root && zombie && gone ? 0 : 1;
}
