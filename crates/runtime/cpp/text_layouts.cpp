#include "text_layouts.h"

#include <algorithm>
#include <cmath>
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

TextRun toRun(const react::AttributedString::Fragment& fragment) {
  const auto& attributes = fragment.textAttributes;
  auto orZero = [](float value) { return std::isnan(value) ? 0 : value; };
  return TextRun{
      .text = rust::String::lossy(fragment.string),
      .font_family = rust::String::lossy(attributes.fontFamily),
      .font_size = attributes.fontSize,
      .font_weight = static_cast<uint16_t>(
          attributes.fontWeight.value_or(react::FontWeight::Regular)),
      .italic = attributes.fontStyle.value_or(react::FontStyle::Normal) != react::FontStyle::Normal,
      .letter_spacing = orZero(attributes.letterSpacing),
      .line_height = orZero(attributes.lineHeight),
      .color = static_cast<uint32_t>(*attributes.foregroundColor),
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

  // Views inside text aren't supported yet. React Native expects a frame for
  // each.
  react::TextMeasurement::Attachments attachments;
  for (const auto& fragment : string.getFragments()) {
    if (fragment.isAttachment()) {
      attachments.push_back({.frame = {}, .isClipped = true});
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
      if (!fragment.isAttachment()) {
        runs.push_back(toRun(fragment));
      }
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
