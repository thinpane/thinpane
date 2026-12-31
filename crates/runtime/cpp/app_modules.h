#pragma once

#include <memory>
#include <string>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "rust/cxx.h"

namespace thinpane {

struct AppModules;
class JsThread;

// Lets JavaScript call one of the modules an app has of its own.
std::shared_ptr<facebook::react::TurboModule> makeAppModule(
    const std::string& name,
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<AppModules>> modules,
    std::weak_ptr<JsThread> thread);

} // namespace thinpane
