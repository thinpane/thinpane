#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "rust/cxx.h"

namespace host {

class Environment;
struct Events;

// The native module behind the hooks for the window.
std::shared_ptr<facebook::react::TurboModule> makeWindow(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const Environment> environment);

// The one behind `BackHandler`.
std::shared_ptr<facebook::react::TurboModule> makeDeviceEventManager(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

} // namespace host
