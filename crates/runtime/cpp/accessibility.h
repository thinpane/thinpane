#pragma once

#include <react/renderer/mounting/ShadowView.h>

namespace host {

struct Accessibility;

// What assistive tools are told about a view, from its props.
Accessibility toAccessibility(const facebook::react::ShadowView& view);

} // namespace host
