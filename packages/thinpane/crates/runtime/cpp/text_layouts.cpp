#include "text_layouts.h"

#include <algorithm>
#include <cmath>
#include <limits>
#include <string>
#include <vector>

#include "thinpane-runtime/src/bridge.rs.h"
#include "view_data.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

// Most lines depend on the width only, so the height isn't in the key then.
bool usesHeight(const react::ParagraphAttributes& paragraph) {
  auto alignment = paragraph.textAlignVertical.value_or(react::TextAlignmentVertical::Auto);
  return paragraph.adjustsFontSizeToFit || alignment == react::TextAlignmentVertical::Center ||
      alignment == react::TextAlignmentVertical::Bottom;
}

react::PreparedTextCacheKey makeKey(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    react::LayoutConstraints constraints,
    float scale) {
  if (!usesHeight(paragraph)) {
    constraints.minimumSize.height = 0;
    constraints.maximumSize.height = std::numeric_limits<float>::infinity();
  }
  // The text has it too.
  constraints.layoutDirection = react::LayoutDirection::Undefined;
  return {
      .attributedString = text,
      .paragraphAttributes = paragraph,
      .layoutConstraints = constraints,
      .pointScaleFactor = scale,
  };
}

// The key for a paragraph's final size. Rounded to physical pixels, because
// Yoga's own rounding leaves small errors that would make keys differ.
react::PreparedTextCacheKey makeKey(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    const react::Size& size,
    float scale) {
  auto round = [scale](float length) { return std::round(length * scale) / scale; };
  const react::Size rounded{.width = round(size.width), .height = round(size.height)};
  return makeKey(
      text, paragraph, react::LayoutConstraints{.minimumSize = rounded, .maximumSize = rounded}, scale);
}

// It follows the layout and not the text's language, like on iOS and Android. There, left
// and right are also mirrored in any layout from right to left.
TextAlignment toAlignment(const react::TextAttributes& attributes) {
  const auto isMirrored = attributes.layoutDirection == react::LayoutDirection::RightToLeft;
  switch (attributes.alignment.value_or(react::TextAlignment::Natural)) {
    case react::TextAlignment::Natural:
    case react::TextAlignment::Start:
    case react::TextAlignment::Left:
      return isMirrored ? TextAlignment::Right : TextAlignment::Left;
    case react::TextAlignment::End:
    case react::TextAlignment::Right:
      return isMirrored ? TextAlignment::Left : TextAlignment::Right;
    case react::TextAlignment::Center:
      return TextAlignment::Center;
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

TextAlignmentVertical toVerticalAlignment(react::TextAlignmentVertical alignment) {
  switch (alignment) {
    case react::TextAlignmentVertical::Auto:
    case react::TextAlignmentVertical::Top:
      return TextAlignmentVertical::Top;
    case react::TextAlignmentVertical::Center:
      return TextAlignmentVertical::Center;
    case react::TextAlignmentVertical::Bottom:
      return TextAlignmentVertical::Bottom;
  }
}

WritingDirection toDirection(react::WritingDirection direction) {
  switch (direction) {
    case react::WritingDirection::Natural:
      return WritingDirection::Auto;
    case react::WritingDirection::LeftToRight:
      return WritingDirection::LeftToRight;
    case react::WritingDirection::RightToLeft:
      return WritingDirection::RightToLeft;
  }
}

LineBreak toLineBreak(react::LineBreak lineBreak) {
  switch (lineBreak) {
    case react::LineBreak::Auto:
    case react::LineBreak::Strict:
      return LineBreak::Strict;
    case react::LineBreak::Normal:
      return LineBreak::Normal;
    case react::LineBreak::Loose:
      return LineBreak::Loose;
  }
}

// The same as on iOS and Android.
constexpr float MIN_FONT_SIZE = 4;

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

// How much larger text is because the user wants that.
float toFontScale(const react::TextAttributes& attributes) {
  if (!attributes.allowFontScaling.value_or(true) || std::isnan(attributes.fontSizeMultiplier)) {
    return 1;
  }
  // Less than 1 means that there's no limit.
  const auto limit = attributes.maxFontSizeMultiplier;
  return limit >= 1 ? std::min(attributes.fontSizeMultiplier, limit)
                    : attributes.fontSizeMultiplier;
}

// The same as on Android.
constexpr uint32_t DEFAULT_SHADOW_COLOR = 0x55000000;

} // namespace

TextRun toTextRun(const react::AttributedString::Fragment& fragment) {
  const auto& attributes = fragment.textAttributes;
  auto orZero = [](float value) { return std::isnan(value) ? 0 : value; };
  auto toColor = [](const react::SharedColor& color) { return static_cast<uint32_t>(*color); };
  const auto fontScale = toFontScale(attributes);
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
      .font_size = attributes.fontSize * fontScale,
      .font_weight = static_cast<uint16_t>(
          attributes.fontWeight.value_or(react::FontWeight::Regular)),
      .italic = attributes.fontStyle.value_or(react::FontStyle::Normal) != react::FontStyle::Normal,
      .letter_spacing = orZero(attributes.letterSpacing) * fontScale,
      .line_height = orZero(attributes.lineHeight) * fontScale,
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

TextParagraph toTextParagraph(
    const react::AttributedString& text, const react::ParagraphAttributes& paragraph) {
  // A paragraph has a single style for these.
  const auto& attributes =
      text.isEmpty() ? text.getBaseTextAttributes() : text.getFragments().front().textAttributes;
  auto direction = attributes.baseWritingDirection;
  auto hasMinimumSize = !std::isnan(paragraph.minimumFontSize);
  auto hasMinimumScale = !hasMinimumSize && !std::isnan(paragraph.minimumFontScale);
  return {
      .alignment = toAlignment(attributes),
      .max_lines = static_cast<size_t>(std::max(paragraph.maximumNumberOfLines, 0)),
      .ellipsize_mode = toEllipsizeMode(paragraph.ellipsizeMode),
      .vertical_alignment = toVerticalAlignment(
          paragraph.textAlignVertical.value_or(react::TextAlignmentVertical::Auto)),
      .direction = toDirection(direction.value_or(react::WritingDirection::Natural)),
      .line_break = toLineBreak(paragraph.lineBreak),
      .fits = paragraph.adjustsFontSizeToFit,
      .min_font_size = hasMinimumSize ? paragraph.minimumFontSize : MIN_FONT_SIZE,
      .min_font_scale = hasMinimumScale ? paragraph.minimumFontScale : 0,
  };
}

rust::Vec<TextCursor> toCursors(const react::AttributedString& text) {
  rust::Vec<TextCursor> cursors;
  const auto& fragments = text.getFragments();
  for (size_t run = 0; run < fragments.size(); run++) {
    const auto cursor = fragments[run].textAttributes.cursor.value_or(react::Cursor::Auto);
    if (cursor != react::Cursor::Auto) {
      cursors.push_back({.run = run, .cursor = toCursor(cursor)});
    }
  }
  return cursors;
}

TextLayouts::TextLayouts(rust::Box<TextContext> context)
    : TextLayoutManager(nullptr), context_(std::move(context)) {}

void TextLayouts::forget() const {
  version_++;
}

react::TextMeasurement TextLayouts::measure(
    const react::AttributedStringBox& text,
    const react::ParagraphAttributes& paragraph,
    const react::TextLayoutContext& context,
    const react::LayoutConstraints& constraints) const {
  const auto& string = text.getValue();
  const auto scale = context.pointScaleFactor;
  const auto version = version_.load();
  auto layout = layOut({makeKey(string, paragraph, constraints, scale), version});
  const auto size = constraints.clamp({(*layout)->width(), (*layout)->height()});

  // Yoga gives text the size it measured, if there's nothing else to go by.
  layouts_.get({makeKey(string, paragraph, size, scale), version}, [&] { return layout; });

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
  return {.size = size, .attachments = std::move(attachments)};
}

react::LinesMeasurements TextLayouts::measureLines(
    const react::AttributedStringBox& text,
    const react::ParagraphAttributes& paragraph,
    const react::Size& size) const {
  // Lines don't depend on the scale, which React Native doesn't say here.
  auto layout = layOut({makeKey(text.getValue(), paragraph, {size, size}, 1), version_});
  react::LinesMeasurements lines;
  for (const auto& line : (*layout)->lines()) {
    lines.emplace_back(
        std::string(line.text),
        react::Rect{
            .origin = {.x = line.x, .y = line.y},
            .size = {.width = line.width, .height = line.height}},
        line.descender,
        line.cap_height,
        line.ascender,
        line.x_height);
  }
  return lines;
}

TextLayouts::Layout TextLayouts::get(
    const react::AttributedString& text,
    const react::ParagraphAttributes& paragraph,
    const react::Size& size,
    float scale) const {
  return layOut({makeKey(text, paragraph, size, scale), version_});
}

TextLayouts::Layout TextLayouts::layOut(const TextLayoutKey& key) const {
  return layouts_.get(key, [&] {
    const auto& [text, paragraph, constraints, scale] = key.text;
    const auto& [minimum, maximum, _] = constraints;
    std::vector<TextRun> runs;
    for (const auto& fragment : text.getFragments()) {
      runs.push_back(toTextRun(fragment));
    }
    return std::make_shared<const rust::Box<TextLayout>>(context_->layout(
        rust::Slice<const TextRun>(runs),
        toTextParagraph(text, paragraph),
        TextBounds{
            .min_width = minimum.width,
            .max_width = maximum.width,
            .min_height = minimum.height,
            .max_height = maximum.height,
            .scale = scale,
        }));
  });
}

} // namespace thinpane
