# CC0. Builds CRTSim Renderer's OBS filter, and installs it with its data. Against an installed
# OBS (libobs and its CMake package, as obs-studio's development files install them on Linux):
#
#   crtsim obs-plugin-data -o data          # or the data folder of a release
#   cmake -S ports/obs -B build -DCRTSIM_DATA_DIR=data
#   cmake --build build && cmake --install build --prefix ~/.config/obs-studio/plugins
#
# Windows and macOS have no development files to install, but the filter needs only OBS's
# headers there: the libobs folder of its source, which CRTSIM_LIBOBS_SOURCE names. Every OBS
# from that version on loads what is built.
#
#   cmake -S ports/obs -B build -DCRTSIM_DATA_DIR=data -DCRTSIM_LIBOBS_SOURCE=obs-studio/libobs
cmake_minimum_required(VERSION 3.16)
project(crtsim-renderer LANGUAGES C)

set(CRTSIM_LIBOBS_SOURCE "" CACHE PATH "The libobs folder of OBS's source, to build with its headers alone")
if(CRTSIM_LIBOBS_SOURCE)
  add_library(crtsim-libobs INTERFACE)
  add_library(OBS::libobs ALIAS crtsim-libobs)
  target_include_directories(crtsim-libobs SYSTEM INTERFACE "${CRTSIM_LIBOBS_SOURCE}")
  if(WIN32)
    # What a DLL is linked by, from the names of what is used of it.
    set(definitions "${CMAKE_CURRENT_SOURCE_DIR}/src/libobs.def")
    set(imports "${CMAKE_CURRENT_BINARY_DIR}/libobs-imports.lib")
    if(MSVC)
      set(make_imports "${CMAKE_AR}" /nologo "/def:${definitions}" /machine:x64 "/out:${imports}")
    else()
      set(make_imports "${CMAKE_DLLTOOL}" -d "${definitions}" -l "${imports}")
    endif()
    add_custom_command(OUTPUT "${imports}" COMMAND ${make_imports} DEPENDS "${definitions}" VERBATIM)
    add_custom_target(crtsim-libobs-imports DEPENDS "${imports}")
    add_dependencies(crtsim-libobs crtsim-libobs-imports)
    target_link_libraries(crtsim-libobs INTERFACE "${imports}")
  endif()
else()
  find_package(libobs REQUIRED)
endif()

add_library(crtsim-renderer MODULE src/crtsim-filter.c)
if(WIN32)
  target_link_libraries(crtsim-renderer PRIVATE OBS::libobs)
else()
  # libobs's file name differs between OBS builds (Ubuntu's libobs.so.0, the Flatpak's
  # libobs.so.30, the Mac app's framework), so the filter names none and binds to the libobs OBS
  # has already loaded.
  target_include_directories(crtsim-renderer SYSTEM PRIVATE
    $<TARGET_PROPERTY:OBS::libobs,INTERFACE_INCLUDE_DIRECTORIES>)
  target_compile_definitions(crtsim-renderer PRIVATE
    $<TARGET_PROPERTY:OBS::libobs,INTERFACE_COMPILE_DEFINITIONS>)
  if(APPLE)
    target_link_options(crtsim-renderer PRIVATE -undefined dynamic_lookup)
  endif()
endif()
set_target_properties(crtsim-renderer PROPERTIES PREFIX "" C_STANDARD 11)
if(MSVC)
  target_compile_options(crtsim-renderer PRIVATE /W4)
else()
  target_compile_options(crtsim-renderer PRIVATE -Wall -Wextra)
endif()

# OBS looks for a user's plugins as <name>/bin/64bit/<name>.so (.dll on Windows) beside
# <name>/data, and on macOS as a bundle, <name>.plugin, whose resources are the data.
set(CRTSIM_DATA_DIR "" CACHE PATH "The filter's data folder, as crtsim obs-plugin-data writes it")
if(APPLE)
  set_target_properties(crtsim-renderer PROPERTIES
    BUNDLE ON BUNDLE_EXTENSION plugin
    MACOSX_BUNDLE_BUNDLE_NAME "CRTSim Renderer"
    MACOSX_BUNDLE_GUI_IDENTIFIER io.github.crativel.crtsim-renderer.obs)
  install(TARGETS crtsim-renderer LIBRARY DESTINATION .)
  set(data_folder crtsim-renderer.plugin/Contents/Resources)
else()
  install(TARGETS crtsim-renderer LIBRARY DESTINATION crtsim-renderer/bin/64bit)
  set(data_folder crtsim-renderer/data)
endif()
if(CRTSIM_DATA_DIR)
  install(DIRECTORY "${CRTSIM_DATA_DIR}/" DESTINATION ${data_folder})
endif()

# The headless driver the parity test runs the filter with: OpenGL on X11, or Direct3D 11 on
# Windows, where it is copied beside obs.dll to run.
option(CRTSIM_OBS_TEST "Build the filter's headless test driver" OFF)
if(CRTSIM_OBS_TEST)
  add_executable(crtsim-obs-render test/render.c)
  target_link_libraries(crtsim-obs-render PRIVATE OBS::libobs)
  if(NOT WIN32)
    find_package(X11 REQUIRED)
    target_link_libraries(crtsim-obs-render PRIVATE X11::X11)
  endif()
endif()
