#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace host {

// JavaScript waits for the size of an image. It's told once, from any thread.
class ImageSizePromise {
 public:
  virtual ~ImageSizePromise() = default;

  // In pixels.
  virtual void resolve(uint32_t width, uint32_t height) = 0;
  virtual void reject(rust::Str reason) = 0;
};

} // namespace host
