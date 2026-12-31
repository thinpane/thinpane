#pragma once

#include <cstdint>

namespace thinpane {

struct FoundView;

// The components of the app itself, as JavaScript last rendered them.
class Elements {
 public:
  virtual ~Elements() = default;

  // Finds the view of one that has this tag, or that something with it is nested in. Has to be
  // called on JavaScript's thread.
  virtual void find(int32_t tag, FoundView& found) const = 0;
};

} // namespace thinpane
