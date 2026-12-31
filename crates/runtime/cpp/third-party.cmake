# The libraries React Native's CMake files link by name. Versions come from
# react-native/gradle/libs.versions.toml, except glog and double-conversion: the
# versions pinned there predate usable CMake support.

include(FetchContent)

# SOURCE_SUBDIR points nowhere so that only the sources are fetched.
FetchContent_Declare(boost
  URL https://archives.boost.io/release/1.83.0/source/boost_1_83_0.tar.gz
  URL_HASH SHA256=c0685b68dd44cc46574cce86c4e17c0f611b15e195be9848dfd0769a0a207628
  SOURCE_SUBDIR none)
FetchContent_Declare(fast_float
  GIT_REPOSITORY https://github.com/fastfloat/fast_float
  GIT_TAG v8.0.0
  GIT_SHALLOW ON
  SOURCE_SUBDIR none)
FetchContent_Declare(folly
  GIT_REPOSITORY https://github.com/facebook/folly
  GIT_TAG v2024.11.18.00
  GIT_SHALLOW ON
  SOURCE_SUBDIR none)
FetchContent_Declare(fmt
  GIT_REPOSITORY https://github.com/fmtlib/fmt
  GIT_TAG 12.1.0
  GIT_SHALLOW ON)
FetchContent_Declare(glog
  GIT_REPOSITORY https://github.com/google/glog
  GIT_TAG v0.7.1
  GIT_SHALLOW ON)
FetchContent_Declare(double-conversion
  GIT_REPOSITORY https://github.com/google/double-conversion
  GIT_TAG v3.4.0
  GIT_SHALLOW ON)

set(BUILD_TESTING OFF)
set(WITH_GFLAGS OFF)
set(WITH_GTEST OFF)
set(WITH_PKGCONFIG OFF)
set(WITH_UNWIND none)
set(CMAKE_POLICY_DEFAULT_CMP0077 NEW)
FetchContent_MakeAvailable(boost fast_float folly fmt glog double-conversion)

# glog exports its whole source directory, where folly mistakes a private header
# for the system's <demangle.h>. Export what an installed glog would instead.
file(COPY ${glog_SOURCE_DIR}/src/glog DESTINATION ${CMAKE_CURRENT_BINARY_DIR}/glog-include
  FILES_MATCHING PATTERN "*.h")
set_target_properties(glog PROPERTIES INTERFACE_INCLUDE_DIRECTORIES
  "$<BUILD_INTERFACE:${CMAKE_CURRENT_BINARY_DIR}/glog-include;${glog_BINARY_DIR}>")

add_library(boost INTERFACE)
target_include_directories(boost SYSTEM INTERFACE ${boost_SOURCE_DIR})

add_library(fast_float INTERFACE)
target_include_directories(fast_float SYSTEM INTERFACE ${fast_float_SOURCE_DIR}/include)

# Android's signal handlers. Every React Native host outside Android leaves it empty.
add_library(glog_init INTERFACE)

# The same files as react-native/ReactAndroid/src/main/jni/third-party/folly.
set(folly_sources
  Conv.cpp
  Demangle.cpp
  FileUtil.cpp
  Format.cpp
  ScopeGuard.cpp
  SharedMutex.cpp
  String.cpp
  Unicode.cpp
  concurrency/CacheLocality.cpp
  container/detail/F14Table.cpp
  detail/FileUtilDetail.cpp
  detail/Futex.cpp
  detail/SplitStringSimd.cpp
  detail/UniqueInstance.cpp
  hash/SpookyHashV2.cpp
  json/dynamic.cpp
  json/json.cpp
  json/json_pointer.cpp
  lang/CString.cpp
  lang/Exception.cpp
  lang/SafeAssert.cpp
  lang/ToAscii.cpp
  memory/detail/MallocImpl.cpp
  net/NetOps.cpp
  portability/SysUio.cpp
  synchronization/ParkingLot.cpp
  synchronization/SanitizeThread.cpp
  system/AtFork.cpp
  system/ThreadId.cpp)
if(WIN32)
  # What Android's system has, for Windows.
  list(APPEND folly_sources
    net/detail/SocketFileDescriptorMap.cpp
    portability/Fcntl.cpp
    portability/Sockets.cpp
    portability/SysMman.cpp
    portability/Unistd.cpp)
endif()
list(TRANSFORM folly_sources PREPEND ${folly_SOURCE_DIR}/folly/)
add_library(folly_runtime STATIC ${folly_sources})
target_include_directories(folly_runtime SYSTEM PUBLIC ${folly_SOURCE_DIR})
# Without weak symbols, folly defines jemalloc's functions as null pointers. On Linux
# AWS-LC, which encrypts requests, then takes `sdallocx` for a function and calls it.
# On macOS AWS-LC doesn't look for it, and weak symbols that nothing defines don't link.
target_compile_definitions(folly_runtime PUBLIC
  FOLLY_NO_CONFIG=1
  FOLLY_CFG_NO_COROUTINES=1
  FOLLY_HAVE_CLOCK_GETTIME=1
  FOLLY_MOBILE=0
  $<$<NOT:$<PLATFORM_ID:Windows>>:FOLLY_HAVE_PTHREAD=1>
  $<$<PLATFORM_ID:Linux>:FOLLY_HAVE_RECVMMSG=1>
  $<$<PLATFORM_ID:Linux>:FOLLY_HAVE_WEAK_SYMBOLS=1>)
target_link_libraries(folly_runtime PUBLIC boost double-conversion fast_float fmt glog)
