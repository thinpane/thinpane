#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "blobs.h"

namespace host {

// The native module behind `XMLHttpRequest`. Its requests end when it goes.
std::shared_ptr<facebook::react::TurboModule> makeNetworking(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker, SharedBlobs blobs);

} // namespace host
