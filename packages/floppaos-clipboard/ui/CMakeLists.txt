# The parts of the clipboard for QML: import org.floppaos.clipboard
cmake_minimum_required(VERSION 3.21)
project(floppaos_clipboard LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick)
find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(KF6 REQUIRED COMPONENTS GlobalAccel)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosclipboard URI org.floppaos.clipboard VERSION 1.0 PLUGIN_TARGET floppaosclipboard OUTPUT_DIRECTORY org/floppaos/clipboard
  SOURCES clipboard.h clipboard.cpp
  QML_FILES Look.qml Rows.qml Push.qml Field.qml ClipboardPanel.qml)
target_link_libraries(floppaosclipboard PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick KF6::GlobalAccel)
set(TO lib/qt6/qml/org/floppaos/clipboard)
install(TARGETS floppaosclipboard LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/clipboard/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/clipboard/floppaosclipboard.qmltypes DESTINATION ${TO})
