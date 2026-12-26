# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes System Settings FloppaOS's own: name, icon, start page, no Help button and no links to other projects' websites, our
Power page in place of KDE's. Usage: own.py <source folder of KDE's systemsettings>. Stops when KDE changed one of the places."""
import sys
from pathlib import Path

app = Path(sys.argv[1]) / "app"


def swap(name, *pairs):
    text = (app / name).read_text()
    for old, new in pairs:
        assert text.count(old) == 1, f"KDE changed {name}: {old[:70]!r} is there {text.count(old)} times"
        text = text.replace(old, new)
    (app / name).write_text(text)


swap("ModuleView.cpp",
     ("        if (activeModule->metaData().value(QStringLiteral(\"X-DocPath\")).isEmpty()) {\n            buttons &= ~KCModule::Help;\n        }",
      "        // FloppaOS: never, it only opens other projects' websites\n        buttons &= ~KCModule::Help;"))
swap("SettingsBase.cpp",
     ("    m_actionCollection->addAction(QStringLiteral(\"help_report_bug\"), m_helpMenu->action(KHelpMenu::menuReportBug));\n"
      "    m_actionCollection->addAction(QStringLiteral(\"help_contents\"), m_helpMenu->action(KHelpMenu::menuHelpContents));\n",
      "    auto problem = m_actionCollection->addAction(QStringLiteral(\"floppaos_problem\"), this, [] {\n"
      "        QDesktopServices::openUrl(QUrl(QStringLiteral(\"https://github.com/KianFloppa/floppaos/issues\")));\n    });\n"
      "    problem->setText(QStringLiteral(\"Report a Problem\"));\n    problem->setIcon(QIcon::fromTheme(QStringLiteral(\"tools-report-bug\")));\n"),
     ("    m_actionCollection->addAction(QStringLiteral(\"help_about_kde\"), m_helpMenu->action(KHelpMenu::menuAboutKDE));\n", ""),
     ("#include <KHelpMenu>\n", "#include <KHelpMenu>\n#include <QDesktopServices>\n"))
swap("SidebarMode.cpp",
     ("                                 QStringLiteral(\"report_bug_in_current_module\"),\n                                 QStringLiteral(\"help_report_bug\"),\n"
      "                                 QStringLiteral(\"help_contents\"),\n                                 QStringLiteral(\"help_about_app\"),\n"
      "                                 QStringLiteral(\"help_about_kde\")};",
      "                                 QStringLiteral(\"floppaos_problem\"),\n                                 QStringLiteral(\"help_about_app\")};"))
swap("main.cpp",
     ("i18n(\"Central configuration center by KDE.\"),\n                               KAboutLicense::GPL,\n                               i18n(\"(c) 2009, Ben Cooksley\"));",
      "QStringLiteral(\"The settings of FloppaOS\"),\n                               KAboutLicense::GPL,\n                               i18n(\"(c) 2009, Ben Cooksley\"),\n"
      "                               QStringLiteral(\"Made from KDE's System Settings, changed for FloppaOS by KianFloppa (2026).\"),\n"
      "                               QStringLiteral(\"https://floppaos.pages.dev\"));"),
     ("QIcon::fromTheme(QStringLiteral(\"preferences-system\"))", "QIcon::fromTheme(QStringLiteral(\"floppaos-settings\"))"),
     ("        startupModule = parser.positionalArguments().constFirst();\n    }\n\n    if (!args.isEmpty()",
      "        startupModule = parser.positionalArguments().constFirst();\n    }\n    if (startupModule == QLatin1String(\"kcm_powerdevilprofilesconfig\")) {\n"
      "        startupModule = QStringLiteral(\"kcm_floppaos_power\");\n    }\n\n    if (!args.isEmpty()"),
     ("            startupModule = parser.positionalArguments().constFirst();\n        }\n\n        if (!startupModule",
      "            startupModule = parser.positionalArguments().constFirst();\n        }\n        if (startupModule == QLatin1String(\"kcm_powerdevilprofilesconfig\")) {\n"
      "            startupModule = QStringLiteral(\"kcm_floppaos_power\");\n        }\n\n        if (!startupModule"))
swap("kcmmetadatahelpers.h",
     ("    auto filter = [](const KPluginMetaData &data) {\n",
      "    auto filter = [](const KPluginMetaData &data) {\n        // FloppaOS has its own Power page (kcm_floppaos_power)\n"
      "        if (data.pluginId() == QLatin1String(\"kcm_powerdevilprofilesconfig\")) {\n            return false;\n        }\n"))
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
