#pragma once

#include <react/renderer/components/scrollview/ScrollViewEventEmitter.h>
#include <react/renderer/components/scrollview/ScrollViewProps.h>
#include <react/renderer/components/scrollview/ScrollViewShadowNode.h>
#include <react/renderer/components/scrollview/ScrollViewState.h>
#include <react/renderer/components/view/ConcreteViewShadowNode.h>
#include <react/renderer/core/ConcreteComponentDescriptor.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

// React Native's own one expects that iOS turns views around that go from right to left.
class ScrollViewShadowNode final : public facebook::react::ConcreteViewShadowNode<
                                       facebook::react::ScrollViewComponentName,
                                       facebook::react::ScrollViewProps,
                                       facebook::react::ScrollViewEventEmitter,
                                       facebook::react::ScrollViewState> {
 public:
  using ConcreteViewShadowNode::ConcreteViewShadowNode;

  static facebook::react::ScrollViewState initialStateData(
      const facebook::react::Props::Shared& props,
      const facebook::react::ShadowNodeFamily::Shared& family,
      const facebook::react::ComponentDescriptor& descriptor);

  void layout(facebook::react::LayoutContext context) override;
  facebook::react::Point getContentOriginOffset(bool includeTransform) const override;

 private:
  facebook::react::Rect placeMirrored();
};

using ScrollViewComponentDescriptor =
    facebook::react::ConcreteComponentDescriptor<ScrollViewShadowNode>;

inline bool isScrollView(const facebook::react::ShadowView& view) {
  return view.componentHandle == ScrollViewShadowNode::Handle();
}

inline bool isMirrored(const facebook::react::LayoutMetrics& metrics) {
  return metrics.layoutDirection == facebook::react::LayoutDirection::RightToLeft;
}

// The others are only for scroll views.
inline const facebook::react::ScrollViewProps& scrollViewProps(
    const facebook::react::ShadowView& view) {
  return static_cast<const facebook::react::ScrollViewProps&>(*view.props);
}

inline const facebook::react::ScrollViewState& scrollViewState(
    const facebook::react::ShadowView& view) {
  return static_cast<const ScrollViewShadowNode::ConcreteState&>(*view.state).getData();
}

// How far the content can move.
facebook::react::Point scrollRange(const facebook::react::ShadowView& view);

} // namespace thinpane
