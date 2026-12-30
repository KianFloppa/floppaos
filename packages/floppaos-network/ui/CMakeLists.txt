# The parts of the network panel for QML: import org.floppaos.network
cmake_minimum_required(VERSION 3.21)
project(floppaos_network LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosnetwork URI org.floppaos.network VERSION 1.0 PLUGIN_TARGET floppaosnetwork OUTPUT_DIRECTORY org/floppaos/network
  SOURCES network.h network.cpp
  QML_FILES Look.qml Rows.qml Spin.qml Signal.qml Flip.qml Push.qml Field.qml Secret.qml Graph.qml Code.qml Entry.qml NetworkPanel.qml)
target_link_libraries(floppaosnetwork PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick)
set(TO lib/qt6/qml/org/floppaos/network)
install(TARGETS floppaosnetwork LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/network/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/network/floppaosnetwork.qmltypes DESTINATION ${TO})
