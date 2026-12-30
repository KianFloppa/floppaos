# The parts of the drives panel for QML: import org.floppaos.drives
cmake_minimum_required(VERSION 3.21)
project(floppaos_drives LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui DBus Qml Quick)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosdrives URI org.floppaos.drives VERSION 1.0 PLUGIN_TARGET floppaosdrives OUTPUT_DIRECTORY org/floppaos/drives
  SOURCES drives.h drives.cpp
  QML_FILES Look.qml Rows.qml Spin.qml Push.qml Field.qml Drive.qml DrivesPanel.qml)
target_link_libraries(floppaosdrives PRIVATE Qt6::Core Qt6::Gui Qt6::DBus Qt6::Qml Qt6::Quick)
set(TO lib/qt6/qml/org/floppaos/drives)
install(TARGETS floppaosdrives LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/drives/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/drives/floppaosdrives.qmltypes DESTINATION ${TO})
