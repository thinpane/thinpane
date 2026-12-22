#include "instance.h"

#include <string>

#include <cxxreact/JSBigString.h>
#include <hermes/hermes.h>
#include <react/runtime/JSRuntimeBindings.h>
#include <react/runtime/JSRuntimeFactory.h>
#include <react/runtime/ReactInstance.h>
#include <react/runtime/TimerManager.h>

#include "js_thread.h"
#include "runtime/src/lib.rs.h"

namespace host {

namespace react = facebook::react;

struct Instance::State {
  std::shared_ptr<rust::Box<Events>> events;
  std::shared_ptr<JsThread> thread;
  std::unique_ptr<react::ReactInstance> react;
};

namespace {

// `console` calls and errors can carry unpaired surrogates, which Rust strings
// can't represent.
rust::String toRust(const std::string& text) {
  return rust::String::lossy(text);
}

std::unique_ptr<facebook::jsi::Runtime> makeHermes() {
  // React Native's scheduler expects the engine to run promise callbacks itself.
  return facebook::hermes::makeHermesRuntime(
      hermes::vm::RuntimeConfig::Builder().withMicrotaskQueue(true).build());
}

JsError toRust(const react::JsErrorHandler::ProcessedError& error) {
  JsError result{.message = toRust(error.message), .stack = {}, .is_fatal = error.isFatal};
  for (const auto& frame : error.stack) {
    result.stack.push_back(StackFrame{
        .function = toRust(frame.methodName),
        .file = toRust(frame.file.value_or("")),
        .line = frame.lineNumber.value_or(0),
        .column = frame.column.value_or(0),
    });
  }
  return result;
}

} // namespace

Instance::Instance(rust::Box<Events> boxedEvents)
    : state_(std::make_unique<State>(
          std::make_shared<rust::Box<Events>>(std::move(boxedEvents)),
          std::make_shared<JsThread>(),
          nullptr)) {
  const auto& events = state_->events;
  const auto& thread = state_->thread;

  auto registry = std::make_unique<Timers>(thread);
  auto* timers = registry.get();
  auto timerManager = std::make_shared<react::TimerManager>(std::move(registry));
  timers->setTimerManager(timerManager);

  state_->react = std::make_unique<react::ReactInstance>(
      std::make_unique<react::JSIRuntimeHolder>(makeHermes()),
      thread,
      timerManager,
      [events](facebook::jsi::Runtime&, const react::JsErrorHandler::ProcessedError& error) {
        (*events)->error(toRust(error));
      });
  timerManager->setRuntimeExecutor(state_->react->getBufferedRuntimeExecutor());

  state_->react->initializeRuntime({}, [events](facebook::jsi::Runtime& runtime) {
    react::bindNativeLogger(runtime, [events](const std::string& message, unsigned int level) {
      (*events)->log(level, toRust(message));
    });
    react::bindNativePerformanceNow(runtime);
  });
}

// The thread stops before the runtime it uses goes away.
Instance::~Instance() {
  state_->thread->quitSynchronous();
}

void Instance::load_script(rust::Slice<const uint8_t> source, rust::Str url) const {
  state_->react->loadScript(
      std::make_unique<react::JSBigStdString>(std::string(source.begin(), source.end())),
      std::string(url));
}

std::unique_ptr<Instance> new_instance(rust::Box<Events> events) {
  return std::make_unique<Instance>(std::move(events));
}

} // namespace host
