#pragma once

#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "blobs.h"

namespace host {

struct Requests;

// The native module behind `XMLHttpRequest`. `requests` end when it goes.
std::shared_ptr<facebook::react::TurboModule> makeNetworking(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Requests>> requests,
    SharedBlobs blobs);

} // namespace host
