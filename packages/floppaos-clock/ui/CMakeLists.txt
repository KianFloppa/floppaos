# The parts of the clock for QML: import org.floppaos.clock. CORE: the core as a library (cargo build in ../core)
cmake_minimum_required(VERSION 3.21)
project(floppaos_clock LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Qt6 6.7 REQUIRED COMPONENTS Core Qml Quick DBus Widgets)
find_package(ECM 6.0.0 REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(KF6 REQUIRED COMPONENTS CoreAddons Declarative KIO Service)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_qml_module(floppaosclock URI org.floppaos.clock VERSION 1.0 PLUGIN_TARGET floppaosclock OUTPUT_DIRECTORY org/floppaos/clock
  SOURCES clock.h clock.cpp events.h events.cpp
  QML_FILES Look.qml Push.qml ClockSign.qml ClockTip.qml Page.qml Agenda.qml Places.qml ClockPanel.qml)
target_link_libraries(floppaosclock PRIVATE ${CORE} Qt6::Core Qt6::Qml Qt6::Quick Qt6::DBus Qt6::Widgets KF6::CoreAddons KF6::CalendarEvents KF6::KIOGui KF6::Service)
# what the core brings along is nobody else's business in the taskbar's process
target_link_options(floppaosclock PRIVATE -Wl,--exclude-libs,ALL -Wl,--gc-sections)
set(TO lib/qt6/qml/org/floppaos/clock)
install(TARGETS floppaosclock LIBRARY DESTINATION ${TO})
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/clock/qmldir ${CMAKE_CURRENT_BINARY_DIR}/org/floppaos/clock/floppaosclock.qmltypes DESTINATION ${TO})
