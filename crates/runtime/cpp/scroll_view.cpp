#include "scroll_view.h"

#include <algorithm>
#include <utility>

namespace thinpane {

namespace react = facebook::react;

react::ScrollViewState ScrollViewShadowNode::initialStateData(
    const react::Props::Shared& props,
    const react::ShadowNodeFamily::Shared&,
    const react::ComponentDescriptor&) {
  return {static_cast<const react::ScrollViewProps&>(*props).contentOffset, {}, 0};
}

void ScrollViewShadowNode::layout(react::LayoutContext context) {
  ConcreteViewShadowNode::layout(context);
  react::Rect content;
  if (isMirrored(getLayoutMetrics())) {
    content = placeMirrored();
  } else {
    for (const auto* child : getLayoutableChildNodes()) {
      content.unionInPlace(child->getLayoutMetrics().frame);
    }
  }
  if (auto state = getStateData(); state.contentBoundingRect != content) {
    state.contentBoundingRect = content;
    setStateData(std::move(state));
  }
}

// Yoga starts at the right edge, so what doesn't fit is at negative positions. Offsets count
// from the left end of the content though, also on iOS and Android, and are never negative.
// Returns the content, with the space on its right.
react::Rect ScrollViewShadowNode::placeMirrored() {
  const auto& metrics = getLayoutMetrics();
  // The nodes may have been moved already, if this isn't their first layout.
  const auto& children = yogaNode_.getChildren();
  auto left = metrics.frame.size.width;
  for (const auto* child : children) {
    left = std::min(left, YGNodeLayoutGetLeft(child));
  }
  const auto hidden = std::max(metrics.borderWidth.left - left, 0.0f);
  react::Rect content;
  for (const auto* child : children) {
    auto& node = *static_cast<YogaLayoutableShadowNode*>(YGNodeGetContext(child));
    auto moved = node.getLayoutMetrics();
    moved.frame.origin.x = YGNodeLayoutGetLeft(child) + hidden;
    if (moved != node.getLayoutMetrics()) {
      node.setLayoutMetrics(moved);
    }
    content.unionInPlace(moved.frame);
  }
  content.size.width = metrics.frame.size.width - left;
  return content;
}

react::Point ScrollViewShadowNode::getContentOriginOffset(bool includeTransform) const {
  const auto offset = getStateData().contentOffset;
  const auto transform = includeTransform ? getTransform() : react::Transform::Identity();
  const auto origin =
      transform * react::Vector{.x = -offset.x, .y = -offset.y, .z = 0.0f, .w = 1.0f};
  return {.x = origin.x, .y = origin.y};
}

react::Point scrollRange(const react::ShadowView& view) {
  // The content starts after the border on one side, and stops at the other.
  const auto content = scrollViewState(view).contentBoundingRect;
  const auto& [width, height] = view.layoutMetrics.frame.size;
  const auto& border = view.layoutMetrics.borderWidth;
  const auto side = isMirrored(view.layoutMetrics) ? border.left : border.right;
  return {
      .x = std::max(content.getMaxX() - (width - side), 0.0f),
      .y = std::max(content.getMaxY() - (height - border.bottom), 0.0f),
  };
}

} // namespace thinpane
