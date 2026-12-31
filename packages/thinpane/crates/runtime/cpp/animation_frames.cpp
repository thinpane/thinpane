#include "animation_frames.h"

#include <react/timing/primitives.h>

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

void AnimationFrames::install(jsi::Runtime& runtime) {
  auto define = [&runtime](const char* name, jsi::HostFunctionType function) {
    runtime.global().setProperty(
        runtime,
        name,
        jsi::Function::createFromHostFunction(
            runtime, jsi::PropNameID::forAscii(runtime, name), 1, std::move(function)));
  };
  define(
      "requestAnimationFrame",
      [self = shared_from_this()](
          jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* arguments, size_t count)
          -> jsi::Value {
        if (count == 0 || !arguments[0].isObject() ||
            !arguments[0].getObject(runtime).isFunction(runtime)) {
          throw jsi::JSError(runtime, "requestAnimationFrame needs a function");
        }
        return self->add(arguments[0].getObject(runtime).getFunction(runtime));
      });
  define(
      "cancelAnimationFrame",
      [self = shared_from_this()](
          jsi::Runtime&, const jsi::Value&, const jsi::Value* arguments, size_t count)
          -> jsi::Value {
        if (count > 0 && arguments[0].isNumber()) {
          self->callbacks_.erase(static_cast<int>(arguments[0].getNumber()));
        }
        return jsi::Value::undefined();
      });
}

int AnimationFrames::add(jsi::Function callback) {
  auto id = ++lastId_;
  if (!stopped_) {
    callbacks_.emplace(id, std::move(callback));
    if (!requested_.exchange(true)) {
      request_();
    }
  }
  return id;
}

void AnimationFrames::start() {
  if (!requested_.exchange(false)) {
    return;
  }
  executor_([self = shared_from_this()](jsi::Runtime& runtime) {
    auto time = react::HighResTimeStamp::now().toDOMHighResTimeStamp();
    // What they add waits for the next frame, and they can cancel each other.
    auto last = self->lastId_;
    auto& callbacks = self->callbacks_;
    while (!callbacks.empty() && callbacks.begin()->first <= last) {
      auto callback = callbacks.extract(callbacks.begin());
      callback.mapped().call(runtime, time);
    }
  });
}

void AnimationFrames::stop() {
  stopped_ = true;
  callbacks_.clear();
}

} // namespace thinpane
