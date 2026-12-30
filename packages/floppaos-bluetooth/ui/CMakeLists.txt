# The parts of the Bluetooth panel for QML: import org.floppaos.bluetooth
cmake_minimum_required(VERSION 3.21)
project(floppaos_bluetooth LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core DBus Gui Qml Quick)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosbluetooth URI org.floppaos.bluetooth VERSION 1.0 PLUGIN_TARGET floppaosbluetooth OUTPUT_DIRECTORY org/floppaos/bluetooth
  SOURCES bluetooth.h bluetooth.cpp
  QML_FILES Look.qml Rows.qml Spin.qml Flip.qml Push.qml Field.qml Kind.qml Entry.qml Player.qml Pairing.qml BluetoothPanel.qml)
target_link_libraries(floppaosbluetooth PRIVATE Qt6::Core Qt6::DBus Qt6::Gui Qt6::Qml Qt6::Quick)
set(TO lib/qt6/qml/org/floppaos/bluetooth)
install(TARGETS floppaosbluetooth LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/bluetooth/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/bluetooth/floppaosbluetooth.qmltypes DESTINATION ${TO})
