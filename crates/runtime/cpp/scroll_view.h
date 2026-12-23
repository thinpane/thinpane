#pragma once

#include <react/renderer/components/scrollview/ScrollViewShadowNode.h>
#include <react/renderer/mounting/ShadowView.h>

namespace host {

inline bool isScrollView(const facebook::react::ShadowView& view) {
  return view.componentHandle == facebook::react::ScrollViewShadowNode::Handle();
}

// These two are only for scroll views.
inline const facebook::react::ScrollViewProps& scrollViewProps(
    const facebook::react::ShadowView& view) {
  return static_cast<const facebook::react::ScrollViewProps&>(*view.props);
}

inline const facebook::react::ScrollViewState& scrollViewState(
    const facebook::react::ShadowView& view) {
  using State = facebook::react::ScrollViewShadowNode::ConcreteState;
  return static_cast<const State&>(*view.state).getData();
}

} // namespace host
