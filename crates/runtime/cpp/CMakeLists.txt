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

# Some of React Native's CMake files use this without including it.
include(${REACT_COMMON_DIR}/cmake-utils/internal/react-native-platform-selector.cmake)

set(react_common_directories
  callinvoker
  cxxreact
  jserrorhandler
  jsiexecutor
  jsinspector-modern
  jsinspector-modern/cdp
  jsinspector-modern/network
  jsinspector-modern/tracing
  jsitooling
  logger
  oscompat
  react/cxxstableapi
  react/debug
  react/featureflags
  react/performance/timeline
  react/renderer/consistency
  react/renderer/debug
  react/renderer/runtimescheduler
  react/runtime
  react/timing
  react/utils
  reactperflogger
  runtimeexecutor)
foreach(directory IN LISTS react_common_directories)
  add_subdirectory(${REACT_COMMON_DIR}/${directory} ReactCommon/${directory})
endforeach()

add_library(host STATIC instance.cpp js_thread.cpp)
target_include_directories(host PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} ${BRIDGE_INCLUDE_DIR})
target_compile_options(host PRIVATE -Wall -Wextra -Werror)
target_link_libraries(host PRIVATE bridgeless hermesvm_a)

# React Native's targets are a mix of object and static libraries that depend on
# each other in cycles. Put all their objects in one library.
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
