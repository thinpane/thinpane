#pragma once

#include <string>
#include <unordered_map>

#include <react/renderer/core/RawValue.h>
#include <react/renderer/graphics/Color.h>
#include <react/renderer/graphics/fromRawValueShared.h>
#include <react/utils/ContextContainer.h>

// Takes the place of React Native's own header, which knows none of these colors.
namespace facebook::react {

// React Native's, which isn't used.
SharedColor parsePlatformColor(const ContextContainer&, int32_t, const RawValue&);

// From the names in `PlatformColorValueTypes.js`.
inline Color toSystemColor(const std::string& name) {
  return name == "AccentColor" ? SystemColor::Accent : SystemColor::AccentText;
}

// Reads what `PlatformColorValueTypes.js` makes.
inline SharedColor parseSystemColor(const ContextContainer&, int32_t, const RawValue& value) {
  using Object = std::unordered_map<std::string, RawValue>;
  if (value.hasType<Object>()) {
    const auto color = static_cast<Object>(value);
    if (const auto name = color.find("system"); name != color.end()) {
      return toSystemColor(static_cast<std::string>(name->second));
    }
  }
  return clearColor();
}

inline void fromRawValue(
    const ContextContainer& context, int32_t surfaceId, const RawValue& value, SharedColor& result) {
  fromRawValueShared(context, surfaceId, value, result, parseSystemColor);
}

} // namespace facebook::react
