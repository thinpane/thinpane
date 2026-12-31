#pragma once

#include <react/renderer/core/ShadowNode.h>

#include "rust/cxx.h"

namespace thinpane {

// Adds the tags of what's in a node, in the order that it's read. Those that aren't mounted are
// among them, as React Native leaves out views that show nothing.
void addInReadingOrder(const facebook::react::ShadowNode& node, rust::Vec<int32_t>& tags);

} // namespace thinpane
