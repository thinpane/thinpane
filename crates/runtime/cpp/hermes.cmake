# Hermes, at the version React Native pins.

file(STRINGS ${REACT_NATIVE_DIR}/sdks/hermes-engine/version.properties hermes_version
  REGEX "^HERMES_VERSION_NAME=")
string(REPLACE "HERMES_VERSION_NAME=" "" hermes_version "${hermes_version}")

# Hermes and React Native have to share one copy of JSI.
set(JSI_DIR ${REACT_COMMON_DIR}/jsi)
set(HERMES_ENABLE_TEST_SUITE OFF)

FetchContent_Declare(hermes
  GIT_REPOSITORY https://github.com/facebook/hermes
  GIT_TAG hermes-v${hermes_version}
  GIT_SHALLOW ON
  EXCLUDE_FROM_ALL)
FetchContent_MakeAvailable(hermes)

# The rest of React Native's JSI, which Hermes's own build doesn't compile.
target_sources(jsi PRIVATE
  ${REACT_COMMON_DIR}/jsi/jsi/JSIDynamic.cpp
  ${REACT_COMMON_DIR}/jsi/jsi/jsilib-$<IF:$<PLATFORM_ID:Windows>,windows,posix>.cpp)
target_link_libraries(jsi PUBLIC folly_runtime glog)
