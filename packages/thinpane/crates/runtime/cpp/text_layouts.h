#pragma once

#include <atomic>
#include <memory>

#include <react/renderer/textlayoutmanager/TextLayoutManager.h>
#include <react/renderer/textlayoutmanager/TextMeasureCache.h>
#include <react/utils/SimpleThreadSafeCache.h>
#include <react/utils/hash_combine.h>

#include "rust/cxx.h"

namespace thinpane {

struct TextContext;
struct TextCursor;
struct TextLayout;
struct TextParagraph;
struct TextRun;

struct TextLayoutKey {
  facebook::react::PreparedTextCacheKey text;
  // Of what else is in the layout. Older ones aren't used again.
  uint32_t version;

  bool operator==(const TextLayoutKey&) const = default;
};

} // namespace thinpane

template <>
struct std::hash<thinpane::TextLayoutKey> {
  size_t operator()(const thinpane::TextLayoutKey& key) const {
    return facebook::react::hash_combine(key.text, key.version);
  }
};

namespace thinpane {

TextRun toTextRun(const facebook::react::AttributedString::Fragment& fragment);

TextParagraph toTextParagraph(
    const facebook::react::AttributedString& text,
    const facebook::react::ParagraphAttributes& paragraph);

// Of the runs that have one.
rust::Vec<TextCursor> toCursors(const facebook::react::AttributedString& text);

// Lays out text in Rust, both to measure it and to draw it. Each fragment of the
// text is a run. Keeps recent layouts, so that text is drawn with the layout that
// measured it.
class TextLayouts final : public facebook::react::TextLayoutManager {
 public:
  using Layout = std::shared_ptr<const rust::Box<TextLayout>>;

  explicit TextLayouts(rust::Box<TextContext> context);

  // Has to be called when the system's colors changed, which layouts have in them.
  void forget() const;

  // Can be called from any thread.
  facebook::react::TextMeasurement measure(
      const facebook::react::AttributedStringBox& text,
      const facebook::react::ParagraphAttributes& paragraph,
      const facebook::react::TextLayoutContext& context,
      const facebook::react::LayoutConstraints& constraints) const override;

  facebook::react::LinesMeasurements measureLines(
      const facebook::react::AttributedStringBox& text,
      const facebook::react::ParagraphAttributes& paragraph,
      const facebook::react::Size& size) const override;

  // The layout to draw a paragraph with, given the size it ended up with.
  Layout get(
      const facebook::react::AttributedString& text,
      const facebook::react::ParagraphAttributes& paragraph,
      const facebook::react::Size& size,
      float scale) const;

 private:
  Layout layOut(const TextLayoutKey& key) const;

  rust::Box<TextContext> context_;
  facebook::react::SimpleThreadSafeCache<
      TextLayoutKey,
      Layout,
      facebook::react::kSimpleThreadSafeCacheSizeCap>
      layouts_;
  mutable std::atomic<uint32_t> version_{};
};

} // namespace thinpane
