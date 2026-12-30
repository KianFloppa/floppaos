# The parts of the sound panel for QML: import org.floppaos.sound
cmake_minimum_required(VERSION 3.21)
project(floppaos_sound LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Qml Quick DBus)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaossound URI org.floppaos.sound VERSION 1.0 PLUGIN_TARGET floppaossound OUTPUT_DIRECTORY org/floppaos/sound
  SOURCES sound.h sound.cpp
  QML_FILES Look.qml Bar.qml Strip.qml Chips.qml Model.qml MicSign.qml SoundPanel.qml)
target_link_libraries(floppaossound PRIVATE Qt6::Core Qt6::Qml Qt6::Quick Qt6::DBus)
set(TO lib/qt6/qml/org/floppaos/sound)
install(TARGETS floppaossound LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/sound/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/sound/floppaossound.qmltypes DESTINATION ${TO})
