#include "text_layouts.h"

#include <algorithm>
#include <cmath>
#include <string>
#include <vector>

#include "runtime/src/lib.rs.h"

namespace host {

namespace react = facebook::react;

namespace {

// Lines depend on the width only, and the direction comes from the text.
react::PreparedTextCacheKey makeKey(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    float minimumWidth,
    float maximumWidth,
    float scale) {
  return {
      .attributedString = text,
      .paragraphAttributes = paragraph,
      .layoutConstraints =
          {.minimumSize = {.width = minimumWidth, .height = 0},
           .maximumSize = {.width = maximumWidth, .height = 0}},
      .pointScaleFactor = scale,
  };
}

// The key for a paragraph's final width. Rounded to physical pixels, because
// Yoga's own rounding leaves small errors that would make keys differ.
react::PreparedTextCacheKey makeKey(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    float width,
    float scale) {
  auto rounded = std::round(width * scale) / scale;
  return makeKey(text, paragraph, rounded, rounded, scale);
}

TextAlignment toAlignment(const react::AttributedString& text) {
  switch (text.getFragments().front().textAttributes.alignment.value_or(
      react::TextAlignment::Natural)) {
    case react::TextAlignment::Natural:
    case react::TextAlignment::Start:
      return TextAlignment::Start;
    case react::TextAlignment::End:
      return TextAlignment::End;
    case react::TextAlignment::Left:
      return TextAlignment::Left;
    case react::TextAlignment::Center:
      return TextAlignment::Center;
    case react::TextAlignment::Right:
      return TextAlignment::Right;
    case react::TextAlignment::Justified:
      return TextAlignment::Justified;
  }
}

EllipsizeMode toEllipsizeMode(react::EllipsizeMode mode) {
  switch (mode) {
    case react::EllipsizeMode::Tail:
      return EllipsizeMode::Tail;
    case react::EllipsizeMode::Head:
      return EllipsizeMode::Head;
    case react::EllipsizeMode::Middle:
      return EllipsizeMode::Middle;
    case react::EllipsizeMode::Clip:
      return EllipsizeMode::Clip;
  }
}

TextTransform toTransform(react::TextTransform transform) {
  switch (transform) {
    case react::TextTransform::None:
    case react::TextTransform::Unset:
      return TextTransform::None;
    case react::TextTransform::Uppercase:
      return TextTransform::Uppercase;
    case react::TextTransform::Lowercase:
      return TextTransform::Lowercase;
    case react::TextTransform::Capitalize:
      return TextTransform::Capitalize;
  }
}

TextDecorationStyle toDecorationStyle(react::TextDecorationStyle style) {
  switch (style) {
    case react::TextDecorationStyle::Solid:
      return TextDecorationStyle::Solid;
    case react::TextDecorationStyle::Double:
      return TextDecorationStyle::Double;
    case react::TextDecorationStyle::Dotted:
      return TextDecorationStyle::Dotted;
    case react::TextDecorationStyle::Dashed:
      return TextDecorationStyle::Dashed;
    case react::TextDecorationStyle::Wavy:
      return TextDecorationStyle::Wavy;
  }
}

// The font features that `fontVariant` stands for.
std::string toFontFeatures(react::FontVariant variant) {
  auto bits = static_cast<unsigned>(variant);
  std::string features;
  auto add = [&](react::FontVariant flag, const std::string& feature) {
    if ((bits & static_cast<unsigned>(flag)) != 0) {
      features += (features.empty() ? "\"" : ", \"") + feature + "\"";
    }
  };
  add(react::FontVariant::SmallCaps, "smcp");
  add(react::FontVariant::OldstyleNums, "onum");
  add(react::FontVariant::LiningNums, "lnum");
  add(react::FontVariant::TabularNums, "tnum");
  add(react::FontVariant::ProportionalNums, "pnum");
  // The stylistic sets follow each other.
  auto first = static_cast<unsigned>(react::FontVariant::StylisticOne);
  for (int set = 1; set <= 20; set++) {
    auto number = std::to_string(set);
    add(static_cast<react::FontVariant>(first << (set - 1)), (set < 10 ? "ss0" : "ss") + number);
  }
  return features;
}

// The same as on Android.
constexpr uint32_t DEFAULT_SHADOW_COLOR = 0x55000000;

TextRun toRun(const react::AttributedString::Fragment& fragment) {
  const auto& attributes = fragment.textAttributes;
  auto orZero = [](float value) { return std::isnan(value) ? 0 : value; };
  auto toColor = [](const react::SharedColor& color) { return static_cast<uint32_t>(*color); };
  auto line = attributes.textDecorationLineType.value_or(react::TextDecorationLineType::None);
  auto both = line == react::TextDecorationLineType::UnderlineStrikethrough;
  // Only means something for views.
  const auto& viewSize = fragment.parentShadowView.layoutMetrics.frame.size;
  auto shadowOffset = attributes.textShadowOffset.value_or(react::Size{});
  return TextRun{
      .text = rust::String::lossy(fragment.string),
      .is_view = fragment.isAttachment(),
      .view_width = viewSize.width,
      .view_height = viewSize.height,
      .font_family = rust::String::lossy(attributes.fontFamily),
      .font_size = attributes.fontSize,
      .font_weight = static_cast<uint16_t>(
          attributes.fontWeight.value_or(react::FontWeight::Regular)),
      .italic = attributes.fontStyle.value_or(react::FontStyle::Normal) != react::FontStyle::Normal,
      .letter_spacing = orZero(attributes.letterSpacing),
      .line_height = orZero(attributes.lineHeight),
      .font_features =
          toFontFeatures(attributes.fontVariant.value_or(react::FontVariant::Default)),
      .transform = toTransform(attributes.textTransform.value_or(react::TextTransform::None)),
      .opacity = std::isnan(attributes.opacity) ? 1 : std::clamp<float>(attributes.opacity, 0, 1),
      .color = toColor(attributes.foregroundColor),
      .background_color = attributes.backgroundColor ? toColor(attributes.backgroundColor) : 0,
      .underline = both || line == react::TextDecorationLineType::Underline,
      .strikethrough = both || line == react::TextDecorationLineType::Strikethrough,
      .decoration_style = toDecorationStyle(
          attributes.textDecorationStyle.value_or(react::TextDecorationStyle::Solid)),
      .decoration_color = toColor(
          attributes.textDecorationColor ? attributes.textDecorationColor
                                         : attributes.foregroundColor),
      .shadow_color =
          attributes.textShadowColor ? toColor(attributes.textShadowColor) : DEFAULT_SHADOW_COLOR,
      .shadow_offset = {.x = shadowOffset.width, .y = shadowOffset.height},
      .shadow_radius = orZero(attributes.textShadowRadius),
  };
}

} // namespace

TextLayouts::TextLayouts() : TextLayoutManager(nullptr), context_(new_text_context()) {}

react::TextMeasurement TextLayouts::measure(
    const react::AttributedStringBox& text,
    const react::ParagraphAttributes& paragraph,
    const react::TextLayoutContext& context,
    const react::LayoutConstraints& constraints) const {
  const auto& string = text.getValue();
  const auto scale = context.pointScaleFactor;
  auto layout = layOut(makeKey(
      string, paragraph, constraints.minimumSize.width, constraints.maximumSize.width, scale));
  const react::Size size{.width = (*layout)->width(), .height = (*layout)->height()};

  // Yoga gives text the width it measured, if there's nothing else to go by.
  layouts_.get(makeKey(string, paragraph, size.width, scale), [&] { return layout; });

  // React Native expects a frame for each view, also for those that were cut.
  const auto& fragments = string.getFragments();
  std::vector<react::TextMeasurement::Attachment> frames(
      fragments.size(), {.frame = {}, .isClipped = true});
  for (const auto& view : (*layout)->views()) {
    frames[view.run] = {
        .frame =
            {.origin = {.x = view.x, .y = view.y},
             .size = {.width = view.width, .height = view.height}},
        .isClipped = false,
    };
  }
  react::TextMeasurement::Attachments attachments;
  for (size_t index = 0; index < fragments.size(); index++) {
    if (fragments[index].isAttachment()) {
      attachments.push_back(frames[index]);
    }
  }
  return {.size = constraints.clamp(size), .attachments = std::move(attachments)};
}

TextLayouts::Layout TextLayouts::get(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    float width,
    float scale) const {
  return layOut(makeKey(text, paragraph, width, scale));
}

TextLayouts::Layout TextLayouts::layOut(const react::PreparedTextCacheKey& key) const {
  return layouts_.get(key, [&] {
    const auto& text = key.attributedString;
    const auto& paragraph = key.paragraphAttributes;
    std::vector<TextRun> runs;
    for (const auto& fragment : text.getFragments()) {
      runs.push_back(toRun(fragment));
    }
    return std::make_shared<const rust::Box<TextLayout>>(context_->layout(
        rust::Slice<const TextRun>(runs),
        TextParagraph{
            .alignment = text.isEmpty() ? TextAlignment::Start : toAlignment(text),
            .max_lines = static_cast<size_t>(std::max(paragraph.maximumNumberOfLines, 0)),
            .ellipsize_mode = toEllipsizeMode(paragraph.ellipsizeMode),
        },
        key.layoutConstraints.minimumSize.width,
        key.layoutConstraints.maximumSize.width,
        key.pointScaleFactor));
  });
}

} // namespace host
