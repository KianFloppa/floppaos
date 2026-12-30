# KDE's list of apps for somebody who wants it back (one-tasks --old)
_shelf="$(/usr/lib/floppaos/one-tasks --login 2>/dev/null)"
if [ -n "$_shelf" ]; then
  export QT_PLUGIN_PATH="$_shelf${QT_PLUGIN_PATH:+:$QT_PLUGIN_PATH}" XDG_DATA_DIRS="$_shelf/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
fi
unset _shelf
