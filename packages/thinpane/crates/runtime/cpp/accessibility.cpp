#include "accessibility.h"

#include <algorithm>
#include <optional>

#include <react/renderer/components/view/ViewProps.h>
#include <react/renderer/components/view/accessibilityPropsConversions.h>

#include "modal.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "text_input.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

LiveRegion toLiveRegion(react::AccessibilityLiveRegion region) {
  switch (region) {
    case react::AccessibilityLiveRegion::None:
      return LiveRegion::None;
    case react::AccessibilityLiveRegion::Polite:
      return LiveRegion::Polite;
    case react::AccessibilityLiveRegion::Assertive:
      return LiveRegion::Assertive;
  }
}

Toggle toToggle(std::optional<bool> isOn) {
  return isOn ? (*isOn ? Toggle::On : Toggle::Off) : Toggle::Unknown;
}

Toggle toToggle(react::AccessibilityState::CheckedState state) {
  switch (state) {
    case react::AccessibilityState::Unchecked:
      return Toggle::Off;
    case react::AccessibilityState::Checked:
      return Toggle::On;
    case react::AccessibilityState::Mixed:
      return Toggle::Mixed;
    case react::AccessibilityState::None:
      return Toggle::Unknown;
  }
}

OptionalNumber toNumber(std::optional<int> number) {
  return {.is_set = number.has_value(), .number = number.value_or(0)};
}

// What React Native calls a press, in `accessibilityActions`.
constexpr auto ACTIVATE = "activate";

bool hasActivate(const react::ViewProps& props) {
  return std::ranges::any_of(
      props.accessibilityActions, [](const auto& action) { return action.name == ACTIVATE; });
}

} // namespace

Accessibility toAccessibility(const react::ShadowView& view) {
  using react::ImportantForAccessibility;
  const auto& props = static_cast<const react::ViewProps&>(*view.props);
  const auto state = props.accessibilityState.value_or(react::AccessibilityState{});
  const auto& value = props.accessibilityValue;
  rust::Vec<rust::String> labelledBy;
  for (const auto& id : props.accessibilityLabelledBy.value) {
    labelledBy.push_back(rust::String::lossy(id));
  }
  rust::Vec<AccessibilityAction> actions;
  for (const auto& [name, label] : props.accessibilityActions) {
    if (name != ACTIVATE) {
      actions.push_back(
          {.name = rust::String::lossy(name), .label = rust::String::lossy(label.value_or(""))});
    }
  }
  return Accessibility{
      .id = rust::String::lossy(props.nativeId),
      .is_element = props.accessible,
      .role = rust::String::lossy(props.role ? toString(*props.role) : props.accessibilityRole),
      .label = rust::String::lossy(props.accessibilityLabel),
      .labelled_by = std::move(labelledBy),
      .hint = rust::String::lossy(props.accessibilityHint),
      .is_hidden = props.accessibilityElementsHidden ||
          props.importantForAccessibility == ImportantForAccessibility::NoHideDescendants,
      .is_ignored = props.importantForAccessibility == ImportantForAccessibility::No,
      .is_modal = props.accessibilityViewIsModal || isModal(view),
      .live_region = toLiveRegion(props.accessibilityLiveRegion),
      .is_disabled = state.disabled,
      .is_busy = state.busy,
      .is_read_only = isTextInput(view) && !textInputProps(view).editable,
      .selected = toToggle(state.selected),
      .expanded = toToggle(state.expanded),
      .checked = toToggle(state.checked),
      .value = toNumber(value.now),
      .min_value = toNumber(value.min),
      .max_value = toNumber(value.max),
      .value_text = rust::String::lossy(value.text.value_or("")),
      .is_pressable = props.events[react::ViewEvents::Offset::Click] ||
          props.onAccessibilityTap || hasActivate(props),
      .actions = std::move(actions),
  };
}

void activate(const react::ShadowView& view) {
  const auto& props = static_cast<const react::ViewProps&>(*view.props);
  const auto& emitter = static_cast<const react::ViewEventEmitter&>(*view.eventEmitter);
  if (hasActivate(props)) {
    emitter.onAccessibilityAction(ACTIVATE);
  } else if (props.onAccessibilityTap) {
    emitter.onAccessibilityTap();
  } else {
    press(emitter);
  }
}

void press(const react::EventEmitter& emitter) {
  // Without a pointer, React Native takes it for a press.
  emitter.dispatchEvent(
      "click",
      react::EventEmitter::defaultPayloadFactory(),
      react::RawEvent::Category::Discrete);
}

} // namespace thinpane
