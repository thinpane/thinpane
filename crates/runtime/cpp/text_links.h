#pragma once

#include <functional>
#include <unordered_set>

#include <react/renderer/core/ShadowNode.h>
#include <react/renderer/mounting/ShadowView.h>

#include "rust/cxx.h"

namespace thinpane {

struct TextLink;

// Calls back with each of the nodes that are in a tree.
void findNodes(
    const facebook::react::ShadowNode& root,
    std::unordered_set<facebook::react::Tag> tags,
    const std::function<void(const facebook::react::ShadowNode&)>& found);

// Whether a text has others in it that can be pressed on their own. Only for text.
bool hasLinks(const facebook::react::ShadowView& text);

// Those, in the order they're in.
rust::Vec<TextLink> toLinks(
    const facebook::react::ShadowNode& text, const facebook::react::ShadowView& view);

} // namespace thinpane
