# Hermes, at the version React Native pins.

file(STRINGS ${REACT_NATIVE_DIR}/sdks/hermes-engine/version.properties hermes_version
  REGEX "^HERMES_VERSION_NAME=")
string(REPLACE "HERMES_VERSION_NAME=" "" hermes_version "${hermes_version}")

# Hermes and React Native have to share one copy of JSI.
set(JSI_DIR ${REACT_COMMON_DIR}/jsi)
set(HERMES_ENABLE_TEST_SUITE OFF)
# React Native's option for what its debugger needs. Releases are smaller and faster without.
set(HERMES_ENABLE_DEBUGGER ${REACT_NATIVE_DEBUG_OPTIMIZED})
set(HERMES_MEMORY_INSTRUMENTATION ${REACT_NATIVE_DEBUG_OPTIMIZED})
# JavaScript's `Intl`. It hasn't been tried with Windows' own ICU yet.
if(NOT WIN32)
  set(HERMES_ENABLE_INTL ON)
endif()

# Boost has assembly for Clang on Windows, but doesn't select it by itself.
if(WIN32)
  set(BOOST_CONTEXT_BINARY_FORMAT pe_clang CACHE STRING "Boost.Context binary format")
endif()

# Its hash is in the command so that it's applied again when it changes.
set(hermes_patch ${CMAKE_CURRENT_SOURCE_DIR}/../../../patches/hermes.patch)
file(SHA256 ${hermes_patch} hermes_patch_hash)

FetchContent_Declare(hermes
  GIT_REPOSITORY https://github.com/facebook/hermes
  GIT_TAG hermes-v${hermes_version}
  GIT_SHALLOW ON
  # Some of its paths are too long for Git's defaults on Windows.
  GIT_CONFIG core.longpaths=true
  PATCH_COMMAND git reset --hard --quiet
  COMMAND git clean --force -d --quiet
  COMMAND ${CMAKE_COMMAND} -E env HERMES_PATCH=${hermes_patch_hash}
    git apply --ignore-whitespace ${hermes_patch}
  # Otherwise it's patched again each time.
  UPDATE_DISCONNECTED ON
  EXCLUDE_FROM_ALL)
FetchContent_MakeAvailable(hermes)

# The name React Native's CMake files use for it.
add_library(hermes-engine::hermesvm ALIAS hermesvm_a)

# The rest of React Native's JSI, which Hermes's own build doesn't compile.
target_sources(jsi PRIVATE
  ${REACT_COMMON_DIR}/jsi/jsi/JSIDynamic.cpp
  ${REACT_COMMON_DIR}/jsi/jsi/jsilib-$<IF:$<PLATFORM_ID:Windows>,windows,posix>.cpp)
target_link_libraries(jsi PUBLIC folly_runtime glog)
