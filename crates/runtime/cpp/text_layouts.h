#pragma once

#include <memory>

#include <react/renderer/textlayoutmanager/TextLayoutManager.h>
#include <react/renderer/textlayoutmanager/TextMeasureCache.h>
#include <react/utils/SimpleThreadSafeCache.h>

#include "rust/cxx.h"

namespace host {

struct TextContext;
struct TextLayout;

// The part of a text that a run of its layout is from. None has the run -1.
const facebook::react::AttributedString::Fragment* findFragment(
    const facebook::react::AttributedString& text, ptrdiff_t run);

// Lays out text in Rust, both to measure it and to draw it. Keeps recent
// layouts, so that text is drawn with the layout that measured it.
class TextLayouts final : public facebook::react::TextLayoutManager {
 public:
  using Layout = std::shared_ptr<const rust::Box<TextLayout>>;

  TextLayouts();

  // Can be called from any thread.
  facebook::react::TextMeasurement measure(
      const facebook::react::AttributedStringBox& text,
      const facebook::react::ParagraphAttributes& paragraph,
      const facebook::react::TextLayoutContext& context,
      const facebook::react::LayoutConstraints& constraints) const override;

  // The layout to draw a paragraph with, given the width it ended up with.
  Layout get(
      const facebook::react::AttributedString& text,
      const facebook::react::ParagraphAttributes& paragraph,
      float width,
      float scale) const;

 private:
  Layout layOut(const facebook::react::PreparedTextCacheKey& key) const;

  rust::Box<TextContext> context_;
  facebook::react::SimpleThreadSafeCache<
      facebook::react::PreparedTextCacheKey,
      Layout,
      facebook::react::kSimpleThreadSafeCacheSizeCap>
      layouts_;
};

} // namespace host
