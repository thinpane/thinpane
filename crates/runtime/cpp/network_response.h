#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace thinpane {

struct HttpHeader;

// JavaScript waits for the response to a request. It's told what comes of it from
// any thread. The total is negative while it isn't known.
class NetworkResponse {
 public:
  virtual ~NetworkResponse() = default;

  // How much of the request's body.
  virtual void sent(double sent, double total) = 0;
  virtual void started(uint16_t status, rust::String url, rust::Vec<HttpHeader> headers) = 0;
  // All of the data.
  virtual void received(rust::String data) = 0;
  virtual void received_blob(rust::Vec<uint8_t> data, rust::String type) = 0;
  // The next part of a text.
  virtual void received_part(rust::String text, double loaded, double total) = 0;
  virtual void progressed(double loaded, double total) = 0;
  virtual void completed() = 0;
  virtual void failed(rust::String reason, bool timed_out) = 0;
};

} // namespace thinpane
