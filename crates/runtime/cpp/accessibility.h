#pragma once

#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

struct Accessibility;

// What assistive tools are told about a view, from its props.
Accessibility toAccessibility(const facebook::react::ShadowView& view);

// Does what a view does for assistive tools when they press it.
void activate(const facebook::react::ShadowView& view);

// Presses what has no pointer on it.
void press(const facebook::react::EventEmitter& emitter);

} // namespace thinpane
