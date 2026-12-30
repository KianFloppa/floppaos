#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""FloppaOS installer step "floppasetup": saves what was ticked on the "Extra apps" page into the new system.

The page (/etc/calamares/branding/floppaos/extra-apps.qml) stores its choices in GlobalStorage as "floppaos_apps" = JSON text
{package: bool}. This step writes the ticked ones to /etc/floppaos/chosen-apps; floppaos-chosen-apps.service installs them at the
first start with internet. Nothing is downloaded here, and without a tick no file is written.

This step never stops the installation: if something is missing it logs a warning, and the apps can be added in System Settings.
"""
import json
import os

import libcalamares

APPS_FILE = "etc/floppaos/chosen-apps"
# Only these names are ever written.
APPS = ("floppaos-streamchat", "floppa-studio", "floppaos-finals-data", "discord", "floppaos-epic", "floppaos-claude",
        "floppaos-cut", "floppaos-beats", "wine", "lact")


def pretty_name():
    return "Saving the Extra apps choices"


def _yes(value):
    return value is True or str(value).strip().lower() in ("true", "yes", "1")


def _stored(gs, key):
    """What a page stored under key: JSON text (or a dict), as a dict; None if there is nothing usable."""
    value = gs.value(key) if gs.contains(key) else None
    if isinstance(value, str):
        try:
            value = json.loads(value)
        except ValueError:
            return None
    return value if isinstance(value, dict) else None


def apps_text(apps):
    """One package a line for everything ticked, or an empty text."""
    if not isinstance(apps, dict):
        return ""
    return "".join(a + "\n" for a in APPS if _yes(apps.get(a)))


def run():
    gs = libcalamares.globalstorage
    root = gs.value("rootMountPoint") if gs.contains("rootMountPoint") else None
    if not root or not os.path.isdir(root):
        libcalamares.utils.warning("floppasetup: no target system mounted, choices not saved")
        return None
    text = apps_text(_stored(gs, "floppaos_apps"))
    if not text:
        return None
    path = os.path.join(root, APPS_FILE)
    try:
        os.makedirs(os.path.dirname(path), mode=0o755, exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        os.chmod(path, 0o644)
    except OSError as e:
        libcalamares.utils.warning("floppasetup: could not write %s: %s" % (path, e))
        return None
    libcalamares.utils.debug("floppasetup: wrote /%s:\n%s" % (APPS_FILE, text))
    return None
