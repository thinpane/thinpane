# React Native's C++, with our patch.

set(react_native_patch ${CMAKE_CURRENT_SOURCE_DIR}/../../../patches/react-native.patch)
file(SHA256 ${react_native_patch} react_native_patch_hash)
file(SHA256 ${REACT_NATIVE_DIR}/package.json react_native_hash)
# Changes with the package and the patch.
set(REACT_NATIVE_SOURCE "${REACT_NATIVE_DIR} ${react_native_hash} ${react_native_patch_hash}")

set(patched_directory ${CMAKE_CURRENT_BINARY_DIR}/react-native)
if(EXISTS ${patched_directory}/source.txt)
  file(READ ${patched_directory}/source.txt patched_source)
endif()
if(NOT "${patched_source}" STREQUAL "${REACT_NATIVE_SOURCE}")
  file(REMOVE_RECURSE ${patched_directory})
  # The copies are new files, unlike with file(COPY), so everything is compiled again.
  execute_process(
    COMMAND ${CMAKE_COMMAND} -E copy_directory
      ${REACT_NATIVE_DIR}/ReactCommon ${patched_directory}/ReactCommon
    COMMAND_ERROR_IS_FATAL ANY)
  # Git would leave out everything if it found a repository around the build.
  execute_process(
    COMMAND ${CMAKE_COMMAND} -E env GIT_CEILING_DIRECTORIES=${CMAKE_CURRENT_BINARY_DIR}
      git apply --ignore-whitespace --include=ReactCommon/* ${react_native_patch}
    WORKING_DIRECTORY ${patched_directory}
    COMMAND_ERROR_IS_FATAL ANY)
  file(WRITE ${patched_directory}/source.txt "${REACT_NATIVE_SOURCE}")
endif()

# React Native's CMake files find their siblings through these.
set(REACT_COMMON_DIR ${patched_directory}/ReactCommon)
set(REACT_ANDROID_DIR ${REACT_NATIVE_DIR}/ReactAndroid)
