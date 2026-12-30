// A desktop as somebody has it who used KDE's own parts for a while: own order of pins, own choices in the tray, icons that were moved
panels().forEach(p => p.remove());
const p = new Panel;
p.location = "bottom"; p.height = 54; p.lengthMode = "fill"; p.floating = false;
const w = ["org.kde.plasma.kickoff", "org.kde.plasma.icontasks", "org.kde.plasma.panelspacer", "org.kde.plasma.systemtray", "org.kde.plasma.digitalclock"].map(n => p.addWidget(n));
const put = (x, group, all) => { x.currentConfigGroup = group; for (const k in all) x.writeConfig(k, all[k]); x.reloadConfig(); };
put(w[1], ["General"], { launchers: ["applications:org.kde.kwrite.desktop", "applications:org.kde.konsole.desktop", "applications:systemsettings.desktop"], iconSpacing: 3, groupingStrategy: 0, middleClickAction: "Close", wheelEnabled: "None", showToolTips: false, fill: false });
put(w[3], ["General"], { hiddenItems: ["org.kde.plasma.clipboard"], shownItems: ["org.kde.plasma.battery", "org.kde.plasma.keyboardlayout"], iconSpacing: 1, scaleIconsToFit: true });
// a second taskbar with names, on the top
const q = new Panel;
q.location = "top"; q.height = 40;
put(q.addWidget("org.kde.plasma.taskmanager"), ["General"], { launchers: ["applications:org.kde.konsole.desktop"], maxStripes: 1 });
desktops().forEach(d => { d.wallpaperPlugin = "org.kde.color"; d.currentConfigGroup = ["Wallpaper", "org.kde.color", "General"]; d.writeConfig("Color", "20,40,60"); d.currentConfigGroup = ["General"]; d.writeConfig("iconSize", 4); d.writeConfig("sortMode", -1); d.writeConfig("positions", JSON.stringify({ "1920x1080": ["1", "3", "desktop:/a.txt", "2", "4"] })); d.reloadConfig(); });
