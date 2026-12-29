#pragma once

#include <react/renderer/components/view/BaseViewProps.h>
#include <react/renderer/core/PropsParserContext.h>

// React Native lets each platform add to the properties of all views. This takes the
// place of its own header, which adds none.
namespace facebook::react {

class HostPlatformViewProps : public BaseViewProps {
 public:
  HostPlatformViewProps() = default;
  HostPlatformViewProps(
      const PropsParserContext& context,
      const HostPlatformViewProps& sourceProps,
      const RawProps& rawProps);

  void setProp(
      const PropsParserContext& context,
      RawPropsPropNameHash hash,
      const char* propName,
      const RawValue& value);

  bool focusable{false};
  // Whether the mouse can select across the texts in it.
  bool selectionArea{false};
  // Like `filter`, for what's behind the view.
  std::vector<FilterFunction> backdropFilter{};
};

} // namespace facebook::react
