#pragma once

#include <string>
#include <vector>

#include <react/renderer/components/view/BaseViewProps.h>
#include <react/renderer/core/PropsParserContext.h>
#include <react/renderer/core/RawValue.h>

// React Native lets each platform add to the properties of all views. This takes the
// place of its own header, which adds none.
namespace facebook::react {

// What a view is for selecting across texts.
enum class SelectionRole { None, Area, List, Row };

// A row of a list, and where it is in the data. That's negative if it isn't there.
struct SelectionRow {
  std::string id;
  int index{-1};

  bool operator==(const SelectionRow&) const = default;
};

void fromRawValue(const PropsParserContext& context, const RawValue& value, SelectionRole& result);
void fromRawValue(const PropsParserContext& context, const RawValue& value, SelectionRow& result);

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
  // Whether there's a listener, which makes a view take files.
  bool onDrop{false};
  SelectionRole selectionRole{SelectionRole::None};
  // The row itself, or those that a list was asked for.
  std::vector<SelectionRow> selectionRows{};
  // Like `filter`, for what's behind the view.
  std::vector<FilterFunction> backdropFilter{};
};

} // namespace facebook::react
