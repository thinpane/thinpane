#pragma once

#include <react/renderer/components/view/primitives.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

enum class Cursor : uint8_t;
struct Frame;
struct Image;
struct ViewData;

Frame toFrame(const facebook::react::Rect& rect);

Cursor toCursor(facebook::react::Cursor cursor);

// What drawing and input need to know about a view, from its props and layout.
ViewData toViewData(const facebook::react::ShadowView& shadowView);

// What an `Image` shows. Only for those.
Image toImage(const facebook::react::ShadowView& view);

} // namespace thinpane
