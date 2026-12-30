#!/bin/bash
# in.sh COMMAND ...: runs something in the session of the lab's user. SPDX-License-Identifier: GPL-3.0-or-later
exec runuser -u b -- env HOME=/home/b USER=b XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=wayland-0 QT_QPA_PLATFORM=wayland XDG_CURRENT_DESKTOP=KDE LIBGL_ALWAYS_SOFTWARE=1 "$@"
