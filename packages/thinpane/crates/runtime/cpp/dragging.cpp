#include "dragging.h"

#include <utility>

#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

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

jsi::Array toArray(jsi::Runtime& runtime, const rust::Vec<Directory>& directories) {
  jsi::Array array(runtime, directories.size());
  for (size_t index = 0; index < directories.size(); index++) {
    jsi::Object directory(runtime);
    directory.setProperty(runtime, "name", toJs(runtime, directories[index].name));
    directory.setProperty(runtime, "uri", toJs(runtime, directories[index].uri));
    directory.setProperty(runtime, "path", toJs(runtime, directories[index].path));
    array.setValueAtIndex(runtime, index, std::move(directory));
  }
  return array;
}

} // namespace

void reportDrag(const react::EventEmitter& emitter, const DragEvent& event, FileMaker files) {
  emitter.dispatchEvent(
      toName(event.action),
      [x = event.x, y = event.y, files = std::move(files), directories = event.directories](
          jsi::Runtime& runtime) {
        // These are like on the web, except for `directories`.
        jsi::Object transfer(runtime);
        transfer.setProperty(
            runtime, "types", jsi::Array::createWithElements(runtime, "Files"));
        transfer.setProperty(runtime, "files", files(runtime));
        transfer.setProperty(runtime, "directories", toArray(runtime, directories));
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

} // namespace thinpane
