#pragma once

#include <cstdint>
#include <memory>
#include <unordered_set>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>

#include "blobs.h"
#include "rust/cxx.h"

namespace thinpane {

struct Sockets;

// The app's WebSockets. They end when this goes.
struct WebSockets {
  rust::Box<Sockets> sockets;
  // The ids of those that get binary messages as blobs. It's only used on
  // JavaScript's thread, and the sockets share it.
  std::shared_ptr<std::unordered_set<int32_t>> withBlobs =
      std::make_shared<std::unordered_set<int32_t>>();
};

// The native module behind `WebSocket`. Blobs are sent with `BlobModule` instead.
std::shared_ptr<facebook::react::TurboModule> makeWebSocketModule(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const WebSockets> webSockets,
    SharedBlobs blobs);

} // namespace thinpane
