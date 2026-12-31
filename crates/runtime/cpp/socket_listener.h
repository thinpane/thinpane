#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace thinpane {

// Is told what happens to a WebSocket, from any thread. `closed` or `failed` is
// last.
class SocketListener {
 public:
  virtual ~SocketListener() = default;

  virtual void opened(rust::String protocol) = 0;
  virtual void received_text(rust::String text) = 0;
  virtual void received_data(rust::Vec<uint8_t> data) = 0;
  virtual void closed(uint16_t code, rust::String reason) = 0;
  virtual void failed(rust::String reason) = 0;
};

} // namespace thinpane
