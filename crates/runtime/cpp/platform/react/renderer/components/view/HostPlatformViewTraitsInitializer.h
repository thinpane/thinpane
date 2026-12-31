#pragma once

#include <react/renderer/components/view/ViewProps.h>
#include <react/renderer/core/ShadowNodeTraits.h>

// Also takes the place of React Native's header.
namespace facebook::react::HostPlatformViewTraitsInitializer {

// Whether a view has to be mounted with its children in it. React Native only knows of
// some of what assistive tools are told, misses shadows without a color, and has none of
// `backdropFilter`, `selectionRole` and `onDrop`.
inline bool formsStackingContext(const ViewProps& props) {
  return props.role || !props.accessibilityRole.empty() || !props.accessibilityLabel.empty() ||
      !props.accessibilityLabelledBy.value.empty() || props.shadowOpacity > 0 ||
      !props.backdropFilter.empty() || props.selectionRole != SelectionRole::None ||
      props.onDrop;
}

// Whether a view has to be mounted, even if it shows nothing.
inline bool formsView(const ViewProps& props) {
  return props.focusable;
}

inline bool isKeyboardFocusable(const ViewProps& props) {
  return props.focusable;
}

} // namespace facebook::react::HostPlatformViewTraitsInitializer
