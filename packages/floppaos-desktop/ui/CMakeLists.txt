# The parts of the desktop for QML: import org.floppaos.desktop
cmake_minimum_required(VERSION 3.21)
project(floppaos_desktop LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick Widgets)
find_package(KF6KIO REQUIRED)
find_package(KF6Config REQUIRED)
find_package(KF6CoreAddons REQUIRED)
find_package(Plasma REQUIRED)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosdesktop URI org.floppaos.desktop VERSION 1.0 PLUGIN_TARGET floppaosdesktop OUTPUT_DIRECTORY org/floppaos/desktop
  SOURCES core.h core.cpp desk.h desk.cpp work.cpp menu.cpp dropzone.h dropzone.cpp
  QML_FILES Icons.qml Spot.qml NameField.qml)
target_link_libraries(floppaosdesktop PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::Widgets KF6::KIOCore KF6::KIOGui KF6::KIOWidgets KF6::ConfigCore KF6::CoreAddons Plasma::Plasma)
set(TO lib/qt6/qml/org/floppaos/desktop)
install(TARGETS floppaosdesktop LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/desktop/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/desktop/floppaosdesktop.qmltypes DESTINATION ${TO})
