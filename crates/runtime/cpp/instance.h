#pragma once

#include <cstdint>
#include <memory>

#include "rust/cxx.h"

namespace host {

struct Events;

// A JavaScript runtime with React Native's scheduler, on its own thread. Only
// types Rust understands appear here; React Native's stay in the .cpp files.
class Instance {
 public:
  explicit Instance(rust::Box<Events> events);
  ~Instance();

  void load_script(rust::Slice<const uint8_t> source, rust::Str url) const;

 private:
  struct State;
  std::unique_ptr<State> state_;
};

std::unique_ptr<Instance> new_instance(rust::Box<Events> events);

} // namespace host
