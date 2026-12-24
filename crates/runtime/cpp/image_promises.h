#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace host {

struct CachedImage;

// What JavaScript waits for when it asks about images. Each is told once, from any
// thread.

class ImageSizePromise {
 public:
  virtual ~ImageSizePromise() = default;

  // In pixels.
  virtual void resolve(uint32_t width, uint32_t height) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class ImagePrefetchPromise {
 public:
  virtual ~ImagePrefetchPromise() = default;

  virtual void resolve(bool is_kept) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class ImageQueryPromise {
 public:
  virtual ~ImageQueryPromise() = default;

  virtual void resolve(rust::Vec<CachedImage> images) = 0;
};

} // namespace host
