#include "HostPlatformViewProps.h"

#include <string>
#include <unordered_map>

#include <react/renderer/components/view/FilterPropsConversions.h>
#include <react/renderer/core/propsConversions.h>

namespace facebook::react {

void fromRawValue(const PropsParserContext&, const RawValue& value, SelectionRole& result) {
  const auto name = value.hasType<std::string>() ? static_cast<std::string>(value) : "";
  if (name == "area") {
    result = SelectionRole::Area;
  } else if (name == "list") {
    result = SelectionRole::List;
  } else if (name == "row") {
    result = SelectionRole::Row;
  } else {
    result = SelectionRole::None;
  }
}

void fromRawValue(const PropsParserContext&, const RawValue& value, SelectionRow& result) {
  result = {};
  if (!value.hasType<std::unordered_map<std::string, RawValue>>()) {
    return;
  }
  const auto map = static_cast<std::unordered_map<std::string, RawValue>>(value);
  if (auto id = map.find("id"); id != map.end() && id->second.hasType<std::string>()) {
    result.id = static_cast<std::string>(id->second);
  }
  if (auto index = map.find("index"); index != map.end() && index->second.hasType<int>()) {
    result.index = static_cast<int>(index->second);
  }
}

HostPlatformViewProps::HostPlatformViewProps(
    const PropsParserContext& context,
    const HostPlatformViewProps& sourceProps,
    const RawProps& rawProps)
    : BaseViewProps(context, sourceProps, rawProps),
      focusable(convertRawProp(context, rawProps, "focusable", sourceProps.focusable, false)),
      onDrop(convertRawProp(context, rawProps, "onDrop", sourceProps.onDrop, false)),
      selectionRole(convertRawProp(
          context, rawProps, "selectionRole", sourceProps.selectionRole, SelectionRole::None)),
      selectionRows(
          convertRawProp(context, rawProps, "selectionRows", sourceProps.selectionRows, {})),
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
    RAW_SET_PROP_SWITCH_CASE_BASIC(onDrop);
    RAW_SET_PROP_SWITCH_CASE_BASIC(selectionRole);
    RAW_SET_PROP_SWITCH_CASE_BASIC(selectionRows);
    RAW_SET_PROP_SWITCH_CASE_BASIC(backdropFilter);
  }
}

} // namespace facebook::react
