#include "instance.h"

#include <chrono>
#include <future>
#include <string>

#include <cxxreact/JSBigString.h>
#include <hermes/hermes.h>
#include <react/featureflags/ReactNativeFeatureFlags.h>
#include <react/featureflags/ReactNativeFeatureFlagsOverridesOSSStable.h>
#include <react/renderer/componentregistry/native/NativeComponentRegistryBinding.h>
#include <react/runtime/JSRuntimeBindings.h>
#include <react/runtime/JSRuntimeFactory.h>
#include <react/runtime/ReactInstance.h>
#include <react/runtime/TimerManager.h>

#include "animation_frames.h"
#include "environment.h"
#include "fabric.h"
#include "js_strings.h"
#include "js_thread.h"
#include "native_modules.h"
#include "runtime/src/bridge.rs.h"
#include "web_sockets.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

struct Instance::State {
  std::shared_ptr<rust::Box<Events>> events;
  std::shared_ptr<JsThread> thread;
  // Belongs to the one below.
  facebook::hermes::HermesRuntime* hermes{nullptr};
  std::unique_ptr<react::ReactInstance> react;
  WindowMetrics metrics;
  std::shared_ptr<Dimensions> dimensions;
  std::shared_ptr<Environment> environment;
  std::shared_ptr<std::string> scriptUrl;
  std::shared_ptr<AnimationFrames> frames;
  std::unique_ptr<Fabric> fabric;
};

namespace {

// What React Native turns on in its releases, and:
class FeatureFlags final : public react::ReactNativeFeatureFlagsOverridesOSSStable {
 public:
  // Report errors from C++ always, without a native module for JavaScript to
  // report them through.
  bool useAlwaysAvailableJSErrorHandling() override {
    return true;
  }

  // Without it, hovering works through events for react-native-windows.
  bool shouldPressibilityUseW3CPointerEventsForHover() override {
    return true;
  }

  // For `focus()` and `blur()` on views.
  bool enableImperativeFocus() override {
    return true;
  }
};

// The flags belong to the process and can be set only once.
void setFeatureFlags() {
  static const bool done = [] {
    react::ReactNativeFeatureFlags::override(std::make_unique<FeatureFlags>());
    return true;
  }();
  (void)done;
}

std::unique_ptr<facebook::hermes::HermesRuntime> makeHermes() {
  // React Native's scheduler expects the engine to run promise callbacks itself.
  return facebook::hermes::makeHermesRuntime(
      hermes::vm::RuntimeConfig::Builder().withMicrotaskQueue(true).build());
}

JsError toJsError(const react::JsErrorHandler::ProcessedError& error) {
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

int32_t getInt(jsi::Runtime& runtime, const jsi::Object& object, const char* name) {
  auto value = object.getProperty(runtime, name);
  return value.isNumber() ? static_cast<int32_t>(value.getNumber()) : 0;
}

// The same, from what React Native passes to JavaScript.
JsError toJsError(jsi::Runtime& runtime, const jsi::Object& error) {
  JsError result{.message = getString(runtime, error, "message"), .stack = {}, .is_fatal = true};
  auto stack = error.getPropertyAsObject(runtime, "stack").asArray(runtime);
  for (size_t index = 0; index < stack.size(runtime); index++) {
    auto frame = stack.getValueAtIndex(runtime, index).asObject(runtime);
    result.stack.push_back(StackFrame{
        .function = getString(runtime, frame, "methodName"),
        .file = getString(runtime, frame, "file"),
        .line = getInt(runtime, frame, "lineNumber"),
        .column = getInt(runtime, frame, "column"),
    });
  }
  return result;
}

// React Native only reports the first fatal error, because phones close the app then.
// Here it keeps running, so the others matter too.
void reportLaterErrors(jsi::Runtime& runtime, std::shared_ptr<rust::Box<Events>> events) {
  auto listener = jsi::Function::createFromHostFunction(
      runtime,
      jsi::PropNameID::forAscii(runtime, "reportLaterErrors"),
      1,
      [events = std::move(events)](
          jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args, size_t) {
        auto hadFatal = runtime.global()
                            .getPropertyAsFunction(runtime, "RN$hasHandledFatalException")
                            .call(runtime);
        auto error = args[0].asObject(runtime);
        if (hadFatal.getBool() && error.getProperty(runtime, "isFatal").getBool()) {
          (*events)->error(toJsError(runtime, error));
        }
        return jsi::Value::undefined();
      });
  runtime.global()
      .getPropertyAsFunction(runtime, "RN$registerExceptionListener")
      .call(runtime, listener);
}

} // namespace

Instance::Instance(
    rust::Box<Events> boxedEvents,
    rust::Box<Requests> requests,
    rust::Box<Sockets> sockets,
    rust::Box<Blobs> blobs,
    rust::Box<TextContext> textContext,
    const WindowMetrics& metrics,
    const Preferences& preferences)
    : state_(std::make_unique<State>()) {
  setFeatureFlags();
  state_->events = std::make_shared<rust::Box<Events>>(std::move(boxedEvents));
  state_->thread = std::make_shared<JsThread>();
  state_->metrics = metrics;
  state_->dimensions = std::make_shared<Dimensions>(metrics);
  state_->scriptUrl = std::make_shared<std::string>();
  const auto& events = state_->events;
  const auto& thread = state_->thread;

  auto registry = std::make_unique<Timers>(thread);
  auto* timers = registry.get();
  auto timerManager = std::make_shared<react::TimerManager>(std::move(registry));
  timers->setTimerManager(timerManager);

  auto hermes = makeHermes();
  state_->hermes = hermes.get();
  state_->react = std::make_unique<react::ReactInstance>(
      std::make_unique<react::JSIRuntimeHolder>(std::move(hermes)),
      thread,
      timerManager,
      [events](jsi::Runtime&, const react::JsErrorHandler::ProcessedError& error) {
        (*events)->error(toJsError(error));
      });
  timerManager->setRuntimeExecutor(state_->react->getBufferedRuntimeExecutor());

  state_->fabric = std::make_unique<Fabric>(*state_->react, events, std::move(textContext));
  state_->frames = std::make_shared<AnimationFrames>(
      state_->react->getBufferedRuntimeExecutor(), [events] { (*events)->frame_requested(); });

  auto jsInvoker = state_->react->createJSCallInvoker();
  state_->environment = std::make_shared<Environment>(jsInvoker, preferences);
  state_->react->initializeRuntime({}, [events,
                                        jsInvoker = std::move(jsInvoker),
                                        requests = std::make_shared<const rust::Box<Requests>>(
                                            std::move(requests)),
                                        webSockets = std::make_shared<const WebSockets>(
                                            WebSockets{.sockets = std::move(sockets)}),
                                        blobs = std::make_shared<const rust::Box<Blobs>>(
                                            std::move(blobs)),
                                        dimensions = state_->dimensions,
                                        environment = state_->environment,
                                        scriptUrl = state_->scriptUrl,
                                        frames = state_->frames](
                                           jsi::Runtime& runtime) {
    react::bindNativeLogger(runtime, [events](const std::string& message, unsigned int level) {
      (*events)->log(level, toRust(message));
    });
    reportLaterErrors(runtime, events);
    installNativeModules(
        runtime,
        jsInvoker,
        events,
        requests,
        webSockets,
        blobs,
        dimensions,
        environment,
        scriptUrl);
    react::bindHasComponentProvider(runtime, Fabric::hasComponent);
    frames->install(runtime);
  });
}

// Ends whatever JavaScript does if that takes too long, as it may never end by itself.
void Instance::interrupt() const {
  auto done = std::make_shared<std::promise<void>>();
  auto finished = done->get_future();
  state_->thread->runOnQueue([done] { done->set_value(); });
  while (finished.wait_for(std::chrono::seconds(1)) == std::future_status::timeout) {
    state_->hermes->asyncTriggerTimeout();
  }
}

// The thread stops before the runtime it uses goes away, and the renderer goes
// before the scheduler it uses.
Instance::~Instance() {
  interrupt();
  state_->fabric->stop();
  state_->thread->runOnQueueSync([this] { state_->frames->stop(); });
  state_->thread->quitSynchronous();
  state_->fabric = nullptr;
}

void Instance::load_script(rust::Slice<const uint8_t> source, rust::Str url) const {
  state_->react->loadScript(
      std::make_unique<react::JSBigStdString>(std::string(source.begin(), source.end())),
      std::string(url),
      [scriptUrl = state_->scriptUrl, url = std::string(url)](jsi::Runtime&) {
        *scriptUrl = url;
      });
}

void Instance::start_app(rust::Str name) const {
  state_->fabric->start(std::string(name), state_->metrics);
}

void Instance::start_fast_refresh(rust::Str path, rust::Str host, uint16_t port) const {
  auto isEnabled = true;
  state_->react->callFunctionOnModule(
      "HMRClient",
      "setup",
      folly::dynamic::array("thinpane", std::string(path), std::string(host), port, isEnabled));
}

void Instance::resize(const WindowMetrics& metrics) const {
  state_->metrics = metrics;
  state_->dimensions->set(metrics);
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter",
      "emit",
      folly::dynamic::array("didUpdateDimensions", state_->dimensions->get()));
  state_->fabric->resize(metrics);
}

void Instance::set_visible(bool isVisible) const {
  state_->environment->setVisible(isVisible);
}

void Instance::set_focused(bool isFocused) const {
  state_->environment->setFocused(isFocused);
}

void Instance::set_preferences(const Preferences& preferences) const {
  state_->environment->setPreferences(preferences);
}

void Instance::set_assisted(bool isAssisted) const {
  state_->environment->setAssisted(isAssisted);
}

void Instance::set_window_state(const WindowState& state) const {
  state_->environment->setWindowState(state);
}

void Instance::take_transaction(Transaction& transaction) const {
  state_->fabric->takeTransaction(transaction);
}

void Instance::touch(const Touch& touch) const {
  state_->fabric->touch(touch);
}

void Instance::mouse(const MouseEvent& event) const {
  state_->fabric->mouse(event);
}

void Instance::focus_changed(int32_t tag, bool isFocused) const {
  state_->fabric->focusChanged(tag, isFocused);
}

void Instance::press(int32_t tag) const {
  state_->fabric->press(tag);
}

void Instance::request_close(int32_t tag) const {
  state_->fabric->requestClose(tag);
}

void Instance::activate(int32_t tag) const {
  state_->fabric->activate(tag);
}

void Instance::accessibility_action(int32_t tag, rust::Str name) const {
  state_->fabric->accessibilityAction(tag, std::string(name));
}

void Instance::key(int32_t tag, const KeyPress& key) const {
  state_->fabric->key(tag, key);
}

void Instance::shortcut(int32_t id) const {
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter", "emit", folly::dynamic::array("shortcutPressed", id));
}

void Instance::ask_to_close() const {
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter", "emit", folly::dynamic::array("windowCloseRequested"));
}

void Instance::text_input(int32_t tag, const TextInputEvent& event) const {
  state_->fabric->textInput(tag, event);
}

void Instance::scrolled(int32_t tag, Offset offset) const {
  state_->fabric->scrolled(tag, offset);
}

void Instance::scroll_phase(int32_t tag, ScrollPhase phase, Offset offset) const {
  state_->fabric->scrollPhaseChanged(tag, phase, offset);
}

void Instance::scroll_let_go(int32_t tag, Offset offset, Offset velocity, Offset target) const {
  state_->fabric->scrollLetGo(tag, offset, velocity, target);
}

void Instance::image_loading(int32_t tag) const {
  state_->fabric->imageLoading(tag);
}

void Instance::image_progressed(int32_t tag, uint64_t loaded, uint64_t total) const {
  state_->fabric->imageProgressed(tag, loaded, total);
}

void Instance::image_loaded(int32_t tag, uint32_t width, uint32_t height) const {
  state_->fabric->imageLoaded(tag, width, height);
}

void Instance::image_failed(int32_t tag, rust::Str reason, uint16_t status) const {
  state_->fabric->imageFailed(tag, std::string(reason), status);
}

void Instance::run_animations() const {
  state_->fabric->runAnimations();
}

void Instance::start_frame() const {
  state_->frames->start();
}

std::unique_ptr<Instance> new_instance(
    rust::Box<Events> events,
    rust::Box<Requests> requests,
    rust::Box<Sockets> sockets,
    rust::Box<Blobs> blobs,
    rust::Box<TextContext> text_context,
    const WindowMetrics& metrics,
    const Preferences& preferences) {
  return std::make_unique<Instance>(
      std::move(events),
      std::move(requests),
      std::move(sockets),
      std::move(blobs),
      std::move(text_context),
      metrics,
      preferences);
}

} // namespace host
