#include "dragging.h"

#include <utility>

#include "runtime/src/bridge.rs.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

const char* toName(DragAction action) {
  switch (action) {
    case DragAction::Enter:
      return "dragEnter";
    case DragAction::Leave:
      return "dragLeave";
    case DragAction::Drop:
      return "drop";
  }
}

} // namespace

void reportDrag(const react::EventEmitter& emitter, const DragEvent& event, FileMaker files) {
  emitter.dispatchEvent(
      toName(event.action),
      [x = event.x, y = event.y, files = std::move(files)](jsi::Runtime& runtime) {
        // These are like on the web.
        jsi::Object transfer(runtime);
        transfer.setProperty(
            runtime, "types", jsi::Array::createWithElements(runtime, "Files"));
        transfer.setProperty(runtime, "files", files(runtime));
        jsi::Object payload(runtime);
        payload.setProperty(runtime, "clientX", x);
        payload.setProperty(runtime, "clientY", y);
        payload.setProperty(runtime, "pageX", x);
        payload.setProperty(runtime, "pageY", y);
        payload.setProperty(runtime, "dataTransfer", std::move(transfer));
        return jsi::Value(std::move(payload));
      },
      react::RawEvent::Category::Discrete);
}

} // namespace host
