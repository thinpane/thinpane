#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "rust/cxx.h"

namespace host {

struct Events;

// The native module behind `useWindowTitle` and `useCloseRequest`.
std::shared_ptr<facebook::react::TurboModule> makeWindow(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

// The one behind `BackHandler`.
std::shared_ptr<facebook::react::TurboModule> makeDeviceEventManager(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

} // namespace host
