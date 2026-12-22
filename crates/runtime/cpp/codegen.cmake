# The C++ React Native generates from the specs of its own native modules and
# components. Its package doesn't include it.

set(codegen_directory ${CMAKE_CURRENT_BINARY_DIR}/codegen)

# The package's path contains its version and the hash of our patch.
if(EXISTS ${codegen_directory}/source.txt)
  file(READ ${codegen_directory}/source.txt codegen_source)
endif()
if(NOT "${codegen_source}" STREQUAL "${REACT_NATIVE_DIR}")
  file(REMOVE_RECURSE ${codegen_directory})
  file(MAKE_DIRECTORY ${codegen_directory})
  execute_process(
    COMMAND node ${CODEGEN_DIR}/lib/cli/combine/combine-js-to-schema-cli.js
      ${codegen_directory}/schema.json ${REACT_NATIVE_DIR}/src ${REACT_NATIVE_DIR}/Libraries
    COMMAND_ERROR_IS_FATAL ANY)
  # "android" selects the portable C++. The Java it also writes is ignored.
  execute_process(
    COMMAND node ${REACT_NATIVE_DIR}/scripts/generate-specs-cli.js
      --platform android
      --schemaPath ${codegen_directory}/schema.json
      --outputDir ${codegen_directory}
      --libraryName FBReactNativeSpec
    COMMAND_ERROR_IS_FATAL ANY)
  file(WRITE ${codegen_directory}/source.txt "${REACT_NATIVE_DIR}")
endif()

set(codegen_components ${codegen_directory}/jni/react/renderer/components)
file(GLOB codegen_sources ${codegen_components}/FBReactNativeSpec/*.cpp)
add_library(react_codegen_rncore OBJECT ${codegen_sources})
target_include_directories(react_codegen_rncore PUBLIC
  ${codegen_directory}/jni
  ${codegen_components}
  ${codegen_components}/FBReactNativeSpec)
target_link_libraries(react_codegen_rncore
  jsi react_nativemodule_core react_renderer_componentregistry rrc_view)
