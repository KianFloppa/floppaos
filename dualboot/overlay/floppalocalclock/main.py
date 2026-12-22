#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""FloppaOS Dual Boot, installer step "floppalocalclock": keep the PC's clock the way Windows wants it.

Windows stores local time in the PC's clock, Linux normally UTC, so after using one the other shows the wrong
time. /etc/adjtime with "LOCAL" makes FloppaOS use local time too. This replaces Calamares' "hwclock" step.
"""
import os

import libcalamares


def pretty_name():
    return "Setting the clock like Windows"


def run():
    root = libcalamares.globalstorage.value("rootMountPoint")
    try:
        with open(os.path.join(root, "etc/adjtime"), "w", encoding="ascii") as f:
            f.write("0.0 0 0.0\n0\nLOCAL\n")
    except OSError as e:
        libcalamares.utils.warning("floppalocalclock: {}".format(e))  # a wrong clock is no reason to stop
    return None
