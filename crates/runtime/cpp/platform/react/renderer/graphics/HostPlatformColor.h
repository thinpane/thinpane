#pragma once

#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>

#include <react/renderer/graphics/ColorComponents.h>
#include <react/utils/hash_combine.h>

// React Native lets each platform have its own colors. This takes the place of its own
// header, whose colors are only numbers.
namespace facebook::react {

// Colors that the user chooses for the whole desktop.
enum class SystemColor : uint8_t { None, Accent, AccentText };

// By their number, in the form of `Color::value`.
inline std::array<std::atomic<int32_t>, 3> systemColors{};

struct Color {
  // 0xAARRGGBB, unless it's one of the system's.
  int32_t value{0};
  // React Native mistakes transparent for no color otherwise.
  bool isDefined{false};
  // Kept instead of its value, which can change while it's in use.
  SystemColor system{SystemColor::None};

  constexpr Color() = default;
  constexpr Color(int32_t value) : value(value), isDefined(true) {}
  constexpr Color(SystemColor system) : isDefined(true), system(system) {}

  constexpr bool operator==(const Color& other) const = default;

  // What it is now.
  constexpr operator int32_t() const {
    return system == SystemColor::None ? value : systemColors[static_cast<size_t>(system)].load();
  }
};

namespace HostPlatformColor {
constexpr Color UndefinedColor{};
}

inline Color hostPlatformColorFromRGBA(uint8_t r, uint8_t g, uint8_t b, uint8_t a) {
  return (a & 0xff) << 24 | (r & 0xff) << 16 | (g & 0xff) << 8 | (b & 0xff);
}

inline Color hostPlatformColorFromComponents(ColorComponents components) {
  auto toByte = [](float component) { return static_cast<uint8_t>(std::round(component * 255)); };
  return hostPlatformColorFromRGBA(
      toByte(components.red),
      toByte(components.green),
      toByte(components.blue),
      toByte(components.alpha));
}

inline float alphaFromHostPlatformColor(Color color) {
  return static_cast<float>((color >> 24) & 0xff);
}

inline float redFromHostPlatformColor(Color color) {
  return static_cast<float>((color >> 16) & 0xff);
}

inline float greenFromHostPlatformColor(Color color) {
  return static_cast<float>((color >> 8) & 0xff);
}

inline float blueFromHostPlatformColor(Color color) {
  return static_cast<float>(color & 0xff);
}

inline bool hostPlatformColorIsColorMeaningful(Color color) noexcept {
  return alphaFromHostPlatformColor(color) > 0;
}

inline ColorComponents colorComponentsFromHostPlatformColor(Color color) {
  // All of the same one.
  const Color now = static_cast<int32_t>(color);
  return {
      .red = redFromHostPlatformColor(now) / 255,
      .green = greenFromHostPlatformColor(now) / 255,
      .blue = blueFromHostPlatformColor(now) / 255,
      .alpha = alphaFromHostPlatformColor(now) / 255,
  };
}

} // namespace facebook::react

template <>
struct std::hash<facebook::react::Color> {
  size_t operator()(const facebook::react::Color& color) const {
    return facebook::react::hash_combine(
        color.value, color.isDefined, static_cast<uint8_t>(color.system));
  }
};
