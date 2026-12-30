# The parts for messages for QML: import org.floppaos.notifications
cmake_minimum_required(VERSION 3.21)
project(floppaos_notifications LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Widgets Network DBus Qml Quick)
find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(KF6 REQUIRED COMPONENTS WindowSystem GlobalAccel KIO)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosnotifications URI org.floppaos.notifications VERSION 1.0 PLUGIN_TARGET floppaosnotifications OUTPUT_DIRECTORY org/floppaos/notifications
  SOURCES notifications.h notifications.cpp files.h files.cpp
  QML_FILES Look.qml Rows.qml Spin.qml Push.qml Field.qml Chart.qml Card.qml Popups.qml Sign.qml NotificationPanel.qml)
target_link_libraries(floppaosnotifications PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets Qt6::Network Qt6::DBus Qt6::Qml Qt6::Quick KF6::WindowSystem KF6::GlobalAccel KF6::KIOCore KF6::KIOGui KF6::KIOWidgets)
set(TO lib/qt6/qml/org/floppaos/notifications)
install(TARGETS floppaosnotifications LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/notifications/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/notifications/floppaosnotifications.qmltypes DESTINATION ${TO})
