#pragma once

#include <cstdint>
#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "rust/cxx.h"

namespace thinpane {

class Environment;
struct Events;

// The tag of the main window's root view, which windows are known by.
constexpr int32_t kMainWindow = 1;

// The native module behind `Window` and the hooks for windows.
std::shared_ptr<facebook::react::TurboModule> makeWindow(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const Environment> environment);

// The one behind `BackHandler`.
std::shared_ptr<facebook::react::TurboModule> makeDeviceEventManager(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

} // namespace thinpane
