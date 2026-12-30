#!/bin/bash
# pretend.sh PART ...: puts a stand-in for a part that is not written yet into this system (as root, in the lab only): it shows its name and
# what it was given from KDE's settings. SPDX-License-Identifier: GPL-3.0-or-later
for p in "$@"; do
  d=/usr/share/plasma/plasmoids/org.floppaos.$p; mkdir -p "$d/contents/ui" "$d/contents/config" /usr/lib/floppaos "/usr/lib/qt6/qml/org/floppaos/$p"
  printf '#!/bin/sh\nexec sleep infinity\n' > "/usr/lib/floppaos/$p"; chmod 755 "/usr/lib/floppaos/$p"
  [ -e "/usr/lib/qt6/qml/org/floppaos/$p/qmldir" ] || echo "module org.floppaos.$p" > "/usr/lib/qt6/qml/org/floppaos/$p/qmldir"
  echo '{"KPackageStructure":"Plasma/Applet","KPlugin":{"Id":"org.floppaos.'"$p"'","Name":"'"$p"'","License":"GPL-3.0+","Icon":"floppaos"},"X-Plasma-API-Minimum-Version":"6.0"}' > "$d/metadata.json"
  cat > "$d/contents/config/main.xml" <<'X'
<?xml version="1.0" encoding="UTF-8"?>
<kcfg xmlns="http://www.kde.org/standards/kcfg/1.0"><kcfgfile name=""/><group name="General"><entry name="launchers" type="StringList"><default></default></entry></group></kcfg>
X
  cat > "$d/contents/ui/main.qml" <<X
import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
PlasmoidItem {
    preferredRepresentation: fullRepresentation
    fullRepresentation: Rectangle {
        Layout.minimumWidth: t.implicitWidth + 16; Layout.preferredWidth: Layout.minimumWidth; color: "#303030"
        Text { id: t; anchors.centerIn: parent; color: "white"; text: "$p " + (Plasmoid.configuration.launchers || []).length }
    }
    Component.onCompleted: console.warn("PRETEND $p", Plasmoid.configuration.launchers)
}
X
done
