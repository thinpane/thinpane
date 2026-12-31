#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "blobs.h"

namespace thinpane {

class JsThread;
struct Requests;

// The native module behind `XMLHttpRequest`. `requests` end when it goes.
std::shared_ptr<facebook::react::TurboModule> makeNetworking(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Requests>> requests,
    SharedBlobs blobs,
    std::weak_ptr<JsThread> thread);

} // namespace thinpane
