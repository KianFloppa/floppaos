# The parts of the tray for QML: import org.floppaos.tray
cmake_minimum_required(VERSION 3.21)
project(floppaos_tray LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Widgets DBus Qml Quick)
find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(KF6 REQUIRED COMPONENTS WindowSystem CoreAddons Config Service KIO)
find_package(Plasma REQUIRED)
find_package(PlasmaQuick REQUIRED)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaostray URI org.floppaos.tray VERSION 1.0 PLUGIN_TARGET floppaostray OUTPUT_DIRECTORY org/floppaos/tray
  SOURCES tray.h tray.cpp applets.h applets.cpp popup.h popup.cpp
  QML_FILES Look.qml Rows.qml Spin.qml Push.qml Cell.qml Sign.qml Behind.qml TrayPage.qml)
target_link_libraries(floppaostray PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets Qt6::DBus Qt6::Qml Qt6::Quick KF6::WindowSystem KF6::CoreAddons KF6::ConfigCore KF6::Service KF6::KIOGui Plasma::Plasma Plasma::PlasmaQuick)
set(TO lib/qt6/qml/org/floppaos/tray)
install(TARGETS floppaostray LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/tray/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/tray/floppaostray.qmltypes DESTINATION ${TO})
