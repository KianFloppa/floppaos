// SPDX-License-Identifier: GPL-2.0-or-later
// Does the work with this number still run? Asked with plain system calls: files in /proc say that they are 0 bytes long.
#pragma once
#include <cerrno>
#include <csignal>
#include <cstring>
#include <fcntl.h>
#include <string>
#include <unistd.h>

inline bool workRuns(long long pid)
{
    if (pid <= 1 || (kill(pid_t(pid), 0) != 0 && errno != EPERM)) {
        return false;
    }
    // the number can belong to another program by now. When its words can't be read, it counts as running: better to wait a
    // little longer than to call good work broken
    const int f = open(("/proc/" + std::to_string(pid) + "/cmdline").c_str(), O_RDONLY | O_CLOEXEC);
    if (f < 0) {
        return errno != ENOENT;
    }
    std::string words;
    char part[4096];
    ssize_t n;
    while ((n = read(f, part, sizeof part)) > 0 || (n < 0 && errno == EINTR)) {
        words.append(part, n > 0 ? size_t(n) : 0);
    }
    close(f);
    // empty: it has ended, only its number is left
    return n < 0 || words.find("floppaos-page") != std::string::npos;
}
