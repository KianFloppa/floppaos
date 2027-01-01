# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes System Settings FloppaOS's own: name, icon, start page, no Help button and no links to other projects' websites, our
Power page in place of KDE's. Usage: own.py <source folder of KDE's systemsettings>. Stops when KDE changed one of the places."""
import sys
from pathlib import Path

app = Path(sys.argv[1]) / "app"
# KDE's page: ours
OWN = {"kcm_powerdevilprofilesconfig": "kcm_floppaos_power", "kcm_landingpage": "kcm_floppaos_home", "kcm_about-distro": "kcm_floppaos_about",
       "kcm_icons": "kcm_floppaos_icons", "floppaos-fortnite": "kcm_floppaos_fortnite", "floppaos-gamemode": "kcm_floppaos_gamemode",
       "floppaos-update": "kcm_floppaos_update", "floppaos-apps": "kcm_floppaos_apps", "floppaos-amd": "kcm_floppaos_amd", "floppaos-numbers": "kcm_floppaos_numbers", "floppaos-living": "kcm_floppaos_living", "floppaos-space": "kcm_floppaos_space",
       "kcm_networkmanagement": "kcm_floppaos_internet", "kcm_pulseaudio": "kcm_floppaos_sound", "kcm_mouse": "kcm_floppaos_mouse"}  # KDE's own is a button there: VPN and special settings
# Pages hardly anybody needs; "kcmshell6 NAME" in a terminal still opens each of them: what to do with cameras and media players
# (Device Actions), Device Auto-Mount, old cameras, KDE's background services, web search keywords, the proxy (a button on Wi-Fi & Internet).
# And KDE's search: the start menu has its own, KRunner is not used any more and the index of all files is off. "Plasma Style" has one entry, ours
HIDDEN = ["kcm_solid_actions", "kcm_device_automounter", "kcm_kamera", "kcm_kded", "kcm_webshortcuts", "kcm_proxy",
          "kcm_plasmasearch", "kcm_krunnersettings", "kcm_baloofile", "kcm_desktoptheme"]


def swap(name, *pairs):
    text = (app / name).read_text()
    for old, new in pairs:
        assert text.count(old) == 1, f"KDE changed {name}: {old[:70]!r} is there {text.count(old)} times"
        text = text.replace(old, new)
    (app / name).write_text(text)


swap("ModuleView.cpp",
     ("metaData().pluginId() != QStringLiteral(\"kcm_landingpage\")", "metaData().pluginId() != QStringLiteral(\"kcm_floppaos_home\")"),
     ("        if (activeModule->metaData().value(QStringLiteral(\"X-DocPath\")).isEmpty()) {\n            buttons &= ~KCModule::Help;\n        }",
      "        // FloppaOS: never, it only opens other projects' websites\n        buttons &= ~KCModule::Help;"))
swap("SettingsBase.cpp",
     ("    m_actionCollection->addAction(QStringLiteral(\"help_report_bug\"), m_helpMenu->action(KHelpMenu::menuReportBug));\n"
      "    m_actionCollection->addAction(QStringLiteral(\"help_contents\"), m_helpMenu->action(KHelpMenu::menuHelpContents));\n",
      "    auto problem = m_actionCollection->addAction(QStringLiteral(\"floppaos_problem\"), this, [] {\n"
      "        QProcess::startDetached(QStringLiteral(\"systemsettings\"), {QStringLiteral(\"kcm_floppaos_about\")});\n    });\n"
      "    problem->setText(QStringLiteral(\"Report a Problem\"));\n    problem->setIcon(QIcon::fromTheme(QStringLiteral(\"tools-report-bug\")));\n"),
     ("    m_actionCollection->addAction(QStringLiteral(\"help_about_kde\"), m_helpMenu->action(KHelpMenu::menuAboutKDE));\n", ""),
     ("setWindowIcon(QIcon::fromTheme(QStringLiteral(\"preferences-system\")));", "setWindowIcon(QIcon::fromTheme(QStringLiteral(\"floppaos-settings\")));"),
     ("metaData.pluginId() == QStringLiteral(\"kcm_landingpage\")", "metaData.pluginId() == QStringLiteral(\"kcm_floppaos_home\")"),
     ("#include <KHelpMenu>\n", "#include <KHelpMenu>\n#include <QProcess>\n"))
swap("SidebarMode.cpp",
     ("                                 QStringLiteral(\"report_bug_in_current_module\"),\n                                 QStringLiteral(\"help_report_bug\"),\n"
      "                                 QStringLiteral(\"help_contents\"),\n                                 QStringLiteral(\"help_about_app\"),\n"
      "                                 QStringLiteral(\"help_about_kde\")};",
      "                                 QStringLiteral(\"floppaos_problem\"),\n                                 QStringLiteral(\"help_about_app\")};"))
swap("main.cpp",
     ("i18n(\"Central configuration center by KDE.\"),\n                               KAboutLicense::GPL,\n                               i18n(\"(c) 2009, Ben Cooksley\"));",
      "QStringLiteral(\"The settings of FloppaOS\"),\n                               KAboutLicense::GPL,\n                               QStringLiteral(\"(c) 2026 KianFloppa, (c) 2005-2026 the authors of KDE's System Settings\"),\n"
      "                               QStringLiteral(\"Made from KDE's System Settings (GPL). Everybody who wrote it: /usr/share/licenses/floppaos-settings/AUTHORS\"),\n"
      "                               QStringLiteral(\"https://floppaos.pages.dev\"));"),
     ("QIcon::fromTheme(QStringLiteral(\"preferences-system\"))", "QIcon::fromTheme(QStringLiteral(\"floppaos-settings\"))"),
     ("int main(int argc, char *argv[])\n", "// KDE's pages that FloppaOS has its own for: other programs still ask for them by their old name\n"
      "static QString ours(const QString &page)\n{\n"
      "    static const QHash<QString, QString> own = {" + ", ".join(f'{{QStringLiteral("{a}"), QStringLiteral("{b}")}}' for a, b in OWN.items()) + "};\n"
      "    return own.value(page, page);\n}\n\nint main(int argc, char *argv[])\n"),
     ("        startupModule = parser.positionalArguments().constFirst();\n    }\n\n    if (!args.isEmpty()",
      "        startupModule = parser.positionalArguments().constFirst();\n    }\n    startupModule = ours(startupModule);\n\n    if (!args.isEmpty()"),
     ("            startupModule = parser.positionalArguments().constFirst();\n        }\n\n        if (!startupModule",
      "            startupModule = parser.positionalArguments().constFirst();\n        }\n        startupModule = ours(startupModule);\n\n        if (!startupModule"))
# the name other programs reach it by stays the same, whatever the address of our website
# the About window: our bug page and version, and no list of people: they have nothing to do with our problems. The license, the GPL, asks for a
# fitting copyright line and its text, so both stay. All names are in the file AUTHORS (PKGBUILD) and untouched in the source.
AUTHORS = [("Ben Cooksley", "Maintainer", "bcooksley@kde.org"), ("Marco Martin", "Author", "mart@kde.org"),
           ("Mathias Soeken", "Developer", "msoeken@informatik.uni-bremen.de"),
           ("Will Stephenson", "Internal module representation, internal module model", "wstephenson@kde.org")]
BUGS = "https://github.com/KianFloppa/floppaos/issues"
swap("main.cpp", ("".join(f'    aboutData.addAuthor(i18n("{n}"), i18n("{w}"), QStringLiteral("{m}"));\n' for n, w, m in AUTHORS),
                  "    aboutData.addAuthor(QStringLiteral(\"KianFloppa\"), QStringLiteral(\"FloppaOS, its own pages and all changes\"));\n"
                  + f'    aboutData.setBugAddress(QByteArrayLiteral("{BUGS}"));\n'
                  f'    aboutData.setCustomAuthorText(QStringLiteral("Something is wrong? {BUGS}"), QStringLiteral("Something is wrong? <a href=\\"{BUGS}\\">Tell us here</a>."));\n'
                  '    if (QFile version(QStringLiteral("/usr/share/floppaos/version")); version.open(QIODevice::ReadOnly)) {\n'
                  '        aboutData.setVersion(version.readAll().trimmed());\n    }\n'),
     ("int main(int argc, char *argv[])\n", "#include <QFile>\n\nint main(int argc, char *argv[])\n"))
swap("main.cpp", ("            aboutData.setDesktopFileName(QStringLiteral(\"systemsettings\"));\n",
                  "            aboutData.setDesktopFileName(QStringLiteral(\"systemsettings\"));\n            aboutData.setOrganizationDomain(QByteArrayLiteral(\"kde.org\"));\n"))
# without KDE's mark in the environment (some ways to start it leave it out) it called itself "KDE System Settings", with KDE's icon
swap("main.cpp", ("aboutData.setDesktopFileName(QStringLiteral(\"kdesystemsettings\"));", "aboutData.setDesktopFileName(QStringLiteral(\"systemsettings\"));"))
swap("kcmmetadatahelpers.h",
     ("    auto filter = [](const KPluginMetaData &data) {\n",
      "    auto filter = [](const KPluginMetaData &data) {\n        // FloppaOS has its own pages for these, or leaves them out\n"
      "        static const QStringList replaced = {" + ", ".join(f'QStringLiteral("{a}")' for a in [*OWN, *HIDDEN]) + "};\n"
      "        if (replaced.contains(data.pluginId())) {\n            return false;\n        }\n"))
swap("qml/IntroPage.qml",
     ("source: \"preferences-system\"", "source: \"floppaos-settings\""),
     ("""                Kirigami.Icon {
                    Layout.alignment: Qt.AlignHCenter
                    source: Qt.resolvedUrl("qrc:/qt/qml/org/kde/systemsettings/plasma-logo.svg")
                    color: Kirigami.Theme.textColor
                    isMask: true
                    implicitWidth: Kirigami.Units.iconSizes.medium
                    implicitHeight: Kirigami.Units.iconSizes.medium
                }
""", ""),
     ("i18n(\"Plasma\")", "\"FloppaOS\""))
swap("systemsettings.desktop",
     ("Icon=preferences-system\nType", "Icon=floppaos-settings\nType"),
     ("X-DocPath=systemsettings/index.html\n", ""),
     ("Exec=systemsettings kcm_powerdevilprofilesconfig", "Exec=systemsettings kcm_floppaos_power"))
print("System Settings is ours")
