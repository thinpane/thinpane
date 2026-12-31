#pragma once

#include <string>

#include <jsi/jsi.h>

#include "rust/cxx.h"

namespace thinpane {

// JavaScript can make strings with unpaired surrogates, which Rust's can't have.
inline rust::String toRust(const std::string& text) {
  return rust::String::lossy(text);
}

inline facebook::jsi::String toJs(facebook::jsi::Runtime& runtime, const rust::String& text) {
  return facebook::jsi::String::createFromUtf8(
      runtime, reinterpret_cast<const uint8_t*>(text.data()), text.size());
}

// Returns an empty string if the property isn't one.
inline rust::String getString(
    facebook::jsi::Runtime& runtime, const facebook::jsi::Object& object, const char* name) {
  auto value = object.getProperty(runtime, name);
  return value.isString() ? toRust(value.getString(runtime).utf8(runtime)) : rust::String();
}

} // namespace thinpane
