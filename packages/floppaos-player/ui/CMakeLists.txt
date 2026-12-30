# The parts of the media player for QML: import org.floppaos.player
cmake_minimum_required(VERSION 3.21)
project(floppaos_player LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Qml Quick)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosplayer URI org.floppaos.player VERSION 1.0 PLUGIN_TARGET floppaosplayer OUTPUT_DIRECTORY org/floppaos/player
  SOURCES player.h player.cpp
  QML_FILES Look.qml Push.qml Track.qml Cover.qml PlayerPanel.qml)
target_link_libraries(floppaosplayer PRIVATE Qt6::Core Qt6::Qml Qt6::Quick)
set(TO lib/qt6/qml/org/floppaos/player)
install(TARGETS floppaosplayer LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/player/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/player/floppaosplayer.qmltypes DESTINATION ${TO})
