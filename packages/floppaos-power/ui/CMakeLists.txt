# The parts of the power panel for QML: import org.floppaos.power
cmake_minimum_required(VERSION 3.21)
project(floppaos_power LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core DBus Gui Qml Quick)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaospower URI org.floppaos.power VERSION 1.0 PLUGIN_TARGET floppaospower OUTPUT_DIRECTORY org/floppaos/power
  SOURCES power.h power.cpp
  QML_FILES Look.qml Push.qml Slide.qml Switch.qml Cell.qml Letters.qml PowerPanel.qml LayoutPanel.qml)
target_link_libraries(floppaospower PRIVATE Qt6::Core Qt6::DBus Qt6::Gui Qt6::Qml Qt6::Quick)
set(TO lib/qt6/qml/org/floppaos/power)
install(TARGETS floppaospower LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/power/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/power/floppaospower.qmltypes DESTINATION ${TO})
