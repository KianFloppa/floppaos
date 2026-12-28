# FloppaOS: use the taskbar with "Kill", but only while it fits the installed plasma-desktop.
# After a Plasma update KDE's own is back until the matching FloppaOS package arrives.
if [ "$(cat /usr/lib/floppaos/taskbar-kde/built-for 2>/dev/null)" = "$(pacman -Q plasma-desktop 2>/dev/null)" ]; then
  export QT_PLUGIN_PATH="/usr/lib/floppaos/taskbar-kde${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}"
fi
