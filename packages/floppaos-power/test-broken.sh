#!/bin/sh
# The two signs say it once each when the core can not be started, and not after a single failure. In a lab with the package in it. SPDX-License-Identifier: GPL-3.0-or-later
cd "$(mktemp -d)" || exit 1; export QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 HOME="$PWD"
echo 'import QtQuick; import org.floppaos.power; Item { Power { part: "power" } Power { part: "keyboard" } }' > a.qml
qml=$(command -v qml6 || echo /usr/lib/qt6/bin/qml)
FLOPPAOS_POWER=/bin/false timeout 12 "$qml" a.qml 2> broken; FLOPPAOS_POWER=/does/not/exist timeout 12 "$qml" a.qml 2> gone
# ends once, then works
printf '#!/bin/sh\n[ -e n ] || { touch n; exit 1; }\necho "{\\"type\\":\\"state\\"}"; exec cat >/dev/null\n' > once; chmod +x once; FLOPPAOS_POWER="$PWD/once" timeout 12 "$qml" a.qml 2> well
for f in broken gone; do for p in power keyboard; do [ "$(grep -c "floppaos-part-broken: $p\$" $f)" = 1 ] || { echo "FAIL $f $p"; cat $f; exit 1; }; done; done
grep -q part-broken well && { echo "FAIL after one failure"; exit 1; }; echo "all good"
