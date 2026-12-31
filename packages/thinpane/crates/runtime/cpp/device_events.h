#pragma once

#include <utility>

#include <jsi/jsi.h>

namespace thinpane {

// Sends an event to what listens with `DeviceEventEmitter` or `NativeEventEmitter`.
template <typename Argument>
void emitDeviceEvent(facebook::jsi::Runtime& runtime, const char* event, Argument&& argument) {
  // Missing until JavaScript has set up React Native.
  auto emitter = runtime.global().getProperty(runtime, "__rctDeviceEventEmitter");
  if (emitter.isObject()) {
    auto object = emitter.getObject(runtime);
    object.getPropertyAsFunction(runtime, "emit")
        .callWithThis(runtime, object, event, std::forward<Argument>(argument));
  }
}

} // namespace thinpane
