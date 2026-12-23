# FloppaOS: use the Mouse page with DPI and polling rate, but only while it fits the installed plasma-desktop.
# After a Plasma update KDE's own page is back until the matching FloppaOS package arrives.
if [ "$(cat /usr/lib/floppaos/mouse-kcm/built-for 2>/dev/null)" = "$(pacman -Q plasma-desktop 2>/dev/null)" ]; then
  export QT_PLUGIN_PATH="/usr/lib/floppaos/mouse-kcm${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}"
fi
