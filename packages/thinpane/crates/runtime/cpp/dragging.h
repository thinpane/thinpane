#pragma once

#include <react/renderer/core/EventEmitter.h>

#include "blobs.h"

namespace thinpane {

struct DragEvent;

// Tells a view's `onDragEnter`, `onDragLeave` or `onDrop`. `files` are the event's.
void reportDrag(
    const facebook::react::EventEmitter& emitter, const DragEvent& event, FileMaker files);

} // namespace thinpane
