#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "rust/cxx.h"

namespace thinpane {

struct Events;

// The native module behind `useShortcut`.
std::shared_ptr<facebook::react::TurboModule> makeShortcuts(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

} // namespace thinpane
