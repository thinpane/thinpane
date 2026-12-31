#include "reading_order.h"

#include <algorithm>
#include <vector>

#include <react/renderer/components/view/YogaLayoutableShadowNode.h>
#include <react/renderer/components/view/YogaStylableProps.h>

#include "scroll_view.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

using Child = std::shared_ptr<const react::ShadowNode>;

bool isAbsolute(const Child& child) {
  const auto* props = dynamic_cast<const react::YogaStylableProps*>(child->getProps().get());
  return props != nullptr &&
      props->yogaStyle.positionType() == facebook::yoga::PositionType::Absolute;
}

// Only for absolute ones.
bool isBefore(const Child& one, const Child& other) {
  const auto metricsOf = [](const Child& child) {
    return static_cast<const react::YogaLayoutableShadowNode&>(*child).getLayoutMetrics();
  };
  const auto a = metricsOf(one);
  const auto b = metricsOf(other);
  if (a.frame.origin.y != b.frame.origin.y) {
    return a.frame.origin.y < b.frame.origin.y;
  }
  return isMirrored(a) ? a.frame.getMaxX() > b.frame.getMaxX()
                       : a.frame.origin.x < b.frame.origin.x;
}

} // namespace

void addInReadingOrder(const react::ShadowNode& node, rust::Vec<int32_t>& tags) {
  auto children = node.getChildren();
  // The app's order is right, except for lists that place their rows on their own: they have them
  // in the order they were made in.
  for (auto start = children.begin(); start != children.end();) {
    start = std::find_if(start, children.end(), isAbsolute);
    const auto end = std::find_if_not(start, children.end(), isAbsolute);
    std::stable_sort(start, end, isBefore);
    start = end;
  }
  for (const auto& child : children) {
    tags.push_back(child->getTag());
    addInReadingOrder(*child, tags);
  }
}

} // namespace thinpane
