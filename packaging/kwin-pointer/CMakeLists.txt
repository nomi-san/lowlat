# The KWin plugin that publishes pointer lock for the session helper.
#
# Built against the KWin it is loaded by: its interface is KWin's internal
# one and is checked by version at load, so a KWin upgrade needs a rebuild.
#
#   cmake -B build packaging/kwin-pointer && cmake --build build
#   install build/lowlatpointer.so into <plugin dir>/kwin/plugins

cmake_minimum_required(VERSION 3.16)
project(lowlat-kwin-pointer LANGUAGES CXX)

# KWin's headers use C++20 comparisons.
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(ECM REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)

# KWin's own package names its link interface without finding it.
find_package(Qt6 REQUIRED COMPONENTS Core DBus Quick Widgets)
find_package(KF6 REQUIRED COMPONENTS Config CoreAddons WindowSystem)
find_package(Wayland REQUIRED COMPONENTS Server)
find_package(epoxy REQUIRED)
find_package(KWin REQUIRED)

add_library(lowlatpointer MODULE main.cpp)
target_link_libraries(lowlatpointer PRIVATE KWin::kwin Qt6::DBus)
install(TARGETS lowlatpointer DESTINATION ${KDE_INSTALL_PLUGINDIR}/kwin/plugins)
