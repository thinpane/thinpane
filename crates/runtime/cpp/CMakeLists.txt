# Builds Hermes and the parts of React Native's C++ we use into static libraries.
# Meta's own desktop host, private/react-native-fantom, is the reference.

cmake_minimum_required(VERSION 3.28)
project(host C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(BUILD_SHARED_LIBS OFF)

# React Native's CMake files find their siblings through these.
set(REACT_COMMON_DIR ${REACT_NATIVE_DIR}/ReactCommon)
set(REACT_ANDROID_DIR ${REACT_NATIVE_DIR}/ReactAndroid)

include(third-party.cmake)
include(hermes.cmake)

add_compile_definitions(RN_BUILDING)
if(WIN32)
  # Windows' <cmath> only has constants like M_PI with this.
  add_compile_definitions(_USE_MATH_DEFINES)
  # We have no modules, and the commands that look for them are too long for Windows.
  set(CMAKE_CXX_SCAN_FOR_MODULES OFF)
endif()

# Some of React Native's CMake files use this without including it.
include(${REACT_COMMON_DIR}/cmake-utils/internal/react-native-platform-selector.cmake)

# Our versions of the headers that React Native has for each platform. They have to be
# found before its own.
include_directories(BEFORE platform)

set(react_common_directories
  callinvoker
  cxxreact
  devtoolsruntimesettings
  hermes/inspector-modern
  jserrorhandler
  jsiexecutor
  jsinspector-modern
  jsinspector-modern/cdp
  jsinspector-modern/network
  jsinspector-modern/tracing
  jsitooling
  logger
  oscompat
  react/bridging
  react/cxxstableapi
  react/debug
  react/featureflags
  react/nativemodule/core
  react/nativemodule/defaults
  react/nativemodule/devtoolsruntimesettings
  react/nativemodule/dom
  react/nativemodule/featureflags
  react/nativemodule/idlecallbacks
  react/nativemodule/intersectionobserver
  react/nativemodule/microtasks
  react/nativemodule/mutationobserver
  react/nativemodule/resizeobserver
  react/nativemodule/viewtransition
  react/nativemodule/webperformance
  react/performance/cdpmetrics
  react/performance/timeline
  react/renderer/animated
  react/renderer/animationbackend
  react/renderer/animations
  react/renderer/attributedstring
  react/renderer/bridging
  react/renderer/componentregistry
  react/renderer/componentregistry/native
  react/renderer/components/image
  react/renderer/components/legacyviewmanagerinterop
  react/renderer/components/modal
  react/renderer/components/root
  react/renderer/components/scrollview
  react/renderer/components/text
  react/renderer/components/unimplementedview
  react/renderer/components/view
  react/renderer/consistency
  react/renderer/core
  react/renderer/css
  react/renderer/debug
  react/renderer/dom
  react/renderer/graphics
  react/renderer/imagemanager
  react/renderer/leakchecker
  react/renderer/mapbuffer
  react/renderer/mounting
  react/renderer/observers/events
  react/renderer/observers/intersection
  react/renderer/observers/mutation
  react/renderer/observers/resize
  react/renderer/runtimescheduler
  react/renderer/scheduler
  react/renderer/telemetry
  react/renderer/textlayoutmanager
  react/renderer/uimanager
  react/renderer/uimanager/consistency
  react/renderer/viewtransition
  react/runtime
  react/timing
  react/utils
  reactperflogger
  runtimeexecutor
  yoga/yoga)
foreach(directory IN LISTS react_common_directories)
  add_subdirectory(${REACT_COMMON_DIR}/${directory} ReactCommon/${directory})
endforeach()

# The name React Native's CMake files use for it.
add_library(yoga ALIAS yogacore)

include(codegen.cmake)

add_library(host STATIC
  accessibility.cpp
  animation_frames.cpp
  app_modules.cpp
  blobs.cpp
  debugger.cpp
  environment.cpp
  fabric.cpp
  feature_flags.cpp
  instance.cpp
  js_thread.cpp
  modal.cpp
  native_modules.cpp
  networking.cpp
  platform/react/renderer/components/view/HostPlatformViewProps.cpp
  scroll_view.cpp
  selectable_text.cpp
  shortcuts.cpp
  text_input.cpp
  text_layouts.cpp
  text_links.cpp
  view_data.cpp
  web_sockets.cpp
  window.cpp
  # The module's own CMake file always adds the ones for Android too.
  ${REACT_COMMON_DIR}/react/renderer/components/textinput/BaseTextInputProps.cpp
  ${REACT_COMMON_DIR}/react/renderer/components/textinput/TextInputEventEmitter.cpp)
target_compile_reactnative_options(host PRIVATE)
target_include_directories(host PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} ${BRIDGE_INCLUDE_DIR})
target_compile_options(host PRIVATE -Wall -Wextra -Werror)
target_link_libraries(host PRIVATE
  bridgeless
  hermes_inspector_modern
  hermesvm_a
  react_nativemodule_defaults
  react_renderer_animations
  react_renderer_scheduler
  rrc_image
  rrc_modal
  rrc_root
  rrc_text
  rrc_unimplementedview
  rrc_view)

# React Native's targets are a mix of object and static libraries that depend on
# each other in cycles. Put all their objects in one library.
target_sources(host PRIVATE $<TARGET_OBJECTS:react_codegen_rncore>)
foreach(directory IN LISTS react_common_directories)
  get_property(targets DIRECTORY ${REACT_COMMON_DIR}/${directory} PROPERTY BUILDSYSTEM_TARGETS)
  foreach(target IN LISTS targets)
    get_target_property(type ${target} TYPE)
    if(type MATCHES "^(OBJECT|STATIC)_LIBRARY$")
      target_sources(host PRIVATE $<TARGET_OBJECTS:${target}>)
    endif()
  endforeach()
endforeach()

# Read by build.rs, in link order.
set(libraries host hermesvm_a boost_context jsi folly_runtime glog fmt double-conversion)
list(TRANSFORM libraries REPLACE "(.+)" "$<TARGET_FILE:\\1>")
list(JOIN libraries "\n" libraries)
file(GENERATE OUTPUT libraries.txt CONTENT "${libraries}\n")
