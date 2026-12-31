#pragma once

#include <cstdint>

#include "rust/cxx.h"

namespace thinpane {

struct CachedImage;
struct Token;

// What JavaScript waits for. Each is told once, from any thread.

class ImageSizePromise {
 public:
  virtual ~ImageSizePromise() = default;

  // In pixels.
  virtual void resolve(uint32_t width, uint32_t height) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class BooleanPromise {
 public:
  virtual ~BooleanPromise() = default;

  virtual void resolve(bool value) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class TextPromise {
 public:
  virtual ~TextPromise() = default;

  virtual void resolve(rust::Str text) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class BytesPromise {
 public:
  virtual ~BytesPromise() = default;

  virtual void resolve(rust::Vec<uint8_t> bytes) = 0;
  virtual void reject(rust::Str reason) = 0;
};

class ImageQueryPromise {
 public:
  virtual ~ImageQueryPromise() = default;

  virtual void resolve(rust::Vec<CachedImage> images) = 0;
};

// JavaScript's functions that want to know of an event, which can be sent often.
class EventListeners {
 public:
  virtual ~EventListeners() = default;

  virtual void send(rust::Vec<Token> value) const = 0;
};

class ValuePromise {
 public:
  virtual ~ValuePromise() = default;

  virtual void resolve(rust::Vec<Token> value) = 0;
  virtual void reject(rust::Str reason) = 0;
};

} // namespace thinpane
