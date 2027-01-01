# The parts of the start menu for QML: import org.floppaos.startmenu
cmake_minimum_required(VERSION 3.21)
project(floppaos_startmenu LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core DBus Gui Qml Quick)
find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(KF6 REQUIRED COMPONENTS KIO Notifications Service)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosstartmenu URI org.floppaos.startmenu VERSION 1.0 PLUGIN_TARGET floppaosstartmenu OUTPUT_DIRECTORY org/floppaos/startmenu
  SOURCES startmenu.h startmenu.cpp
  QML_FILES Look.qml Field.qml Push.qml App.qml Pins.qml StartPanel.qml)
target_link_libraries(floppaosstartmenu PRIVATE Qt6::Core Qt6::DBus Qt6::Gui Qt6::Qml Qt6::Quick KF6::KIOGui KF6::KIOWidgets KF6::Notifications KF6::Service)
set(TO lib/qt6/qml/org/floppaos/startmenu)
install(TARGETS floppaosstartmenu LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/startmenu/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/startmenu/floppaosstartmenu.qmltypes DESTINATION ${TO})
