#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Lets every app show its own icon: takes an icon theme's redrawn versions of other people's apps out (scalable/apps).

  icon-own-apps.py <theme dir> <list of system icon names>

Fluent draws thousands of apps in its own style (Discord with a shadow around it, for example), which looks different from
the app's own icon in its window or tray. What stays: names on the list (icons that KDE's Breeze has too: settings, tools,
KDE's own programs) and names of the system by their beginning. The rest falls back to the icon the app itself installs.
"""
import os
import re
import shutil
import sys

SYSTEM = re.compile(r"(accessories|applications|preferences|system|utilities|multimedia|network|input|user|start-here|distributor-logo"
                    r"|org\.kde\.|kcm|kde|yast|image-missing)", re.I)


def main():
    apps = os.path.join(sys.argv[1], "scalable", "apps")
    listed = set(open(sys.argv[2], encoding="utf-8").read().split())
    names = os.listdir(apps)
    stays = {n for n in names if os.path.splitext(n)[0] in listed or SYSTEM.match(n)}
    # a system name that is only a link to an app's drawing keeps the drawing
    for n in stays:
        path = os.path.join(apps, n)
        real = os.path.realpath(path)
        if os.path.islink(path) and os.path.exists(real) and os.path.dirname(real) == os.path.realpath(apps) \
                and os.path.basename(real) not in stays:
            os.unlink(path)
            shutil.copyfile(real, path)
    for n in set(names) - stays:
        os.unlink(os.path.join(apps, n))
    print(f"{sys.argv[1]}: {len(stays)} system icons stay, {len(names) - len(stays)} redrawn app icons are out")


main()
