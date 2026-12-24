#pragma once

#include <react/renderer/components/view/ViewProps.h>
#include <react/renderer/core/ShadowNodeTraits.h>

// Also takes the place of React Native's header.
namespace facebook::react::HostPlatformViewTraitsInitializer {

inline bool formsStackingContext(const ViewProps& /*props*/) {
  return false;
}

// Whether a view has to be mounted, even if it shows nothing.
inline bool formsView(const ViewProps& props) {
  return props.focusable;
}

inline bool isKeyboardFocusable(const ViewProps& props) {
  return props.focusable;
}

} // namespace facebook::react::HostPlatformViewTraitsInitializer
