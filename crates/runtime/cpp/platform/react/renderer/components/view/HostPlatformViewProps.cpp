#include "HostPlatformViewProps.h"

#include <react/renderer/components/view/FilterPropsConversions.h>
#include <react/renderer/core/propsConversions.h>

namespace facebook::react {

HostPlatformViewProps::HostPlatformViewProps(
    const PropsParserContext& context,
    const HostPlatformViewProps& sourceProps,
    const RawProps& rawProps)
    : BaseViewProps(context, sourceProps, rawProps),
      focusable(convertRawProp(context, rawProps, "focusable", sourceProps.focusable, false)),
      selectionArea(convertRawProp(
          context, rawProps, "selectionArea", sourceProps.selectionArea, false)),
      backdropFilter(convertRawProp(
          context, rawProps, "backdropFilter", sourceProps.backdropFilter, {})) {}

void HostPlatformViewProps::setProp(
    const PropsParserContext& context,
    RawPropsPropNameHash hash,
    const char* propName,
    const RawValue& value) {
  BaseViewProps::setProp(context, hash, propName, value);

  static auto defaults = HostPlatformViewProps{};

  switch (hash) {
    RAW_SET_PROP_SWITCH_CASE_BASIC(focusable);
    RAW_SET_PROP_SWITCH_CASE_BASIC(selectionArea);
    RAW_SET_PROP_SWITCH_CASE_BASIC(backdropFilter);
  }
}

} // namespace facebook::react
