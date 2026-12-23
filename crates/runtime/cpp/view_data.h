#pragma once

#include <react/renderer/mounting/ShadowView.h>

namespace host {

struct ViewData;

// What drawing and input need to know about a view, from its props and layout.
ViewData toViewData(const facebook::react::ShadowView& shadowView);

} // namespace host
