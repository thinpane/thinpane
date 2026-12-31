#pragma once

#include <react/renderer/components/image/ImageShadowNode.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

inline bool isImage(const facebook::react::ShadowView& view) {
  return view.componentHandle == facebook::react::ImageShadowNode::Handle();
}

// Only for images.
inline const facebook::react::ImageState& imageState(const facebook::react::ShadowView& view) {
  using State = facebook::react::ImageShadowNode::ConcreteState;
  return static_cast<const State&>(*view.state).getData();
}

} // namespace thinpane
