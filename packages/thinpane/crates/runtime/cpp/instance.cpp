#include "instance.h"

#include <chrono>
#include <future>
#include <mutex>
#include <string>

#include <cxxreact/JSBigString.h>
#include <folly/ScopeGuard.h>
#include <hermes/inspector-modern/chrome/HermesRuntimeTargetDelegate.h>
#include <hermes/hermes.h>
#include <react/renderer/componentregistry/native/NativeComponentRegistryBinding.h>
#include <react/renderer/core/DynamicEventPayload.h>
#include <react/renderer/core/EventEmitter.h>
#include <react/renderer/uimanager/UIManagerBinding.h>
#include <react/runtime/JSRuntimeBindings.h>
#include <react/runtime/JSRuntimeFactory.h>
#include <react/runtime/ReactInstance.h>
#include <react/runtime/TimerManager.h>

#include "animation_frames.h"
#include "debugger.h"
#include "environment.h"
#include "fabric.h"
#include "feature_flags.h"
#include "js_strings.h"
#include "js_thread.h"
#include "native_modules.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "web_sockets.h"
#include "window.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

struct Instance::State {
  // If the app can be debugged.
  std::shared_ptr<Debugger> debugger;
  std::shared_ptr<rust::Box<Events>> events;
  std::shared_ptr<JsThread> thread;
  // Belongs to the one below.
  facebook::hermes::HermesRuntime* hermes{nullptr};
  std::unique_ptr<react::ReactInstance> react;
  // The main window's.
  WindowMetrics metrics;
  SharedBlobs blobs;
  std::shared_ptr<Dimensions> dimensions;
  std::shared_ptr<Environment> environment;
  std::shared_ptr<std::string> scriptUrl;
  std::shared_ptr<AnimationFrames> frames;
  std::unique_ptr<Fabric> fabric;
};

namespace {

// Hermes keeps it while the app runs, and reads functions and strings from it.
class BigScript final : public react::JSBigString {
 public:
  explicit BigScript(rust::Box<Script> script) : script_(std::move(script)) {}

  bool isAscii() const override {
    return false;
  }

  // It doesn't end with a zero. Hermes copies source code to add one.
  const char* c_str() const override {
    return reinterpret_cast<const char*>(script_->bytes().data());
  }

  size_t size() const override {
    return script_->bytes().size();
  }

 private:
  rust::Box<Script> script_;
};

std::unique_ptr<facebook::hermes::HermesRuntime> makeHermes() {
  // React Native's scheduler expects the engine to run promise callbacks itself.
  return facebook::hermes::makeHermesRuntime(
      hermes::vm::RuntimeConfig::Builder().withMicrotaskQueue(true).build());
}

// The same as `JSIRuntimeHolder`, but its JavaScript can be debugged.
class HermesHolder final : public react::JSRuntime {
 public:
  explicit HermesHolder(std::unique_ptr<facebook::hermes::HermesRuntime> hermes)
      : hermes_(std::move(hermes)), target_(hermes_, *hermes_) {}

  jsi::Runtime& getRuntime() noexcept override {
    return *hermes_;
  }

  react::jsinspector_modern::RuntimeTargetDelegate& getRuntimeTargetDelegate() override {
    return target_;
  }

  void unstable_initializeOnJsThread() override {
    hermes_->registerForProfiling();
  }

 private:
  std::shared_ptr<facebook::hermes::HermesRuntime> hermes_;
  react::jsinspector_modern::HermesRuntimeTargetDelegate target_;
};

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
  JsError result{
      .message = getString(runtime, error, "message"),
      .stack = {},
      .is_fatal = error.getProperty(runtime, "isFatal").getBool()};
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

// Reports every error. React Native itself leaves out those that LogBox shows, and the
// fatal ones after the first, because phones close the app then. Here it keeps running.
void reportErrors(jsi::Runtime& runtime, std::shared_ptr<rust::Box<Events>> events) {
  auto listener = jsi::Function::createFromHostFunction(
      runtime,
      jsi::PropNameID::forAscii(runtime, "reportErrors"),
      1,
      [events = std::move(events)](
          jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args, size_t) {
        auto error = args[0].asObject(runtime);
        (*events)->error(toJsError(runtime, error));
        error.getPropertyAsFunction(runtime, "preventDefault").call(runtime);
        return jsi::Value::undefined();
      });
  runtime.global()
      .getPropertyAsFunction(runtime, "RN$registerExceptionListener")
      .call(runtime, listener);
}

// Returns whether they changed. The whole process has the same, like the desktop.
bool setSystemColors(const Preferences& preferences) {
  auto set = [](react::SystemColor color, uint32_t value) {
    const auto to = static_cast<int32_t>(value);
    return react::systemColors[static_cast<size_t>(color)].exchange(to) != to;
  };
  const auto isAccentNew = set(react::SystemColor::Accent, preferences.accent_color);
  return set(react::SystemColor::AccentText, preferences.accent_text_color) || isAccentNew;
}

} // namespace

Instance::Instance(
    rust::Box<Events> boxedEvents,
    rust::Box<Requests> requests,
    rust::Box<Sockets> sockets,
    rust::Box<Blobs> blobs,
    rust::Box<TextContext> textContext,
    const WindowMetrics& metrics,
    const Preferences& preferences,
    rust::Box<AppModules> modules,
    rust::Box<AppComponents> components,
    std::shared_ptr<Debugger> debugger)
    : state_(std::make_unique<State>()) {
  setFeatureFlags();
  setSystemColors(preferences);
  state_->debugger = std::move(debugger);
  state_->events = std::make_shared<rust::Box<Events>>(std::move(boxedEvents));
  state_->thread = std::make_shared<JsThread>();
  state_->metrics = metrics;
  state_->dimensions = std::make_shared<Dimensions>(metrics);
  state_->scriptUrl = std::make_shared<std::string>();
  state_->blobs = std::make_shared<const rust::Box<Blobs>>(std::move(blobs));
  const auto& events = state_->events;
  const auto& thread = state_->thread;

  auto registry = std::make_unique<Timers>(thread);
  auto* timers = registry.get();
  auto timerManager = std::make_shared<react::TimerManager>(std::move(registry));
  timers->setTimerManager(timerManager);

  auto hermes = makeHermes();
  state_->hermes = hermes.get();
  state_->react = std::make_unique<react::ReactInstance>(
      std::make_unique<HermesHolder>(std::move(hermes)),
      thread,
      timerManager,
      [events](jsi::Runtime&, const react::JsErrorHandler::ProcessedError& error) {
        (*events)->error(toJsError(error));
      },
      state_->debugger ? &state_->debugger->target() : nullptr);
  timerManager->setRuntimeExecutor(state_->react->getBufferedRuntimeExecutor());

  auto appComponents =
      std::make_shared<const rust::Box<AppComponents>>(std::move(components));
  state_->fabric = std::make_unique<Fabric>(
      *state_->react, events, std::move(textContext), appComponents);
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
                                        blobs = state_->blobs,
                                        dimensions = state_->dimensions,
                                        environment = state_->environment,
                                        scriptUrl = state_->scriptUrl,
                                        frames = state_->frames,
                                        modules = std::make_shared<const rust::Box<AppModules>>(
                                            std::move(modules)),
                                        appComponents = std::move(appComponents),
                                        fabric = state_->fabric.get(),
                                        thread = std::weak_ptr(thread)](
                                           jsi::Runtime& runtime) {
    react::bindNativeLogger(runtime, [events](const std::string& message, unsigned int level) {
      (*events)->log(level, toRust(message));
    });
    reportErrors(runtime, events);
    (*modules)->set_elements(fabric->elements());
    installNativeModules(
        runtime,
        jsInvoker,
        events,
        requests,
        webSockets,
        blobs,
        dimensions,
        environment,
        scriptUrl,
        modules,
        thread);
    react::bindHasComponentProvider(runtime, [appComponents](const std::string& name) {
      return Fabric::hasComponent(name) || (*appComponents)->has(name);
    });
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
  if (state_->debugger) {
    // JavaScript goes on if it stopped at a breakpoint.
    state_->debugger->thread().runOnQueueSync([this] { state_->react->unregisterFromInspector(); });
  }
  interrupt();
  state_->fabric->stop();
  state_->thread->runOnQueueSync([this] { state_->frames->stop(); });
  state_->thread->quitSynchronous();
  state_->fabric = nullptr;
}

void Instance::load_script(rust::Box<Script> script, rust::Str url) const {
  state_->react->loadScript(
      std::make_unique<BigScript>(std::move(script)),
      std::string(url),
      [scriptUrl = state_->scriptUrl, url = std::string(url)](jsi::Runtime&) {
        *scriptUrl = url;
      });
}

void Instance::start_app(rust::Str name) const {
  state_->fabric->start(std::string(name), state_->metrics);
}

void Instance::start_errors() const {
  state_->fabric->startErrors(state_->metrics);
}

void Instance::start_fast_refresh(rust::Str path, rust::Str host, uint16_t port) const {
  auto isEnabled = true;
  state_->react->callFunctionOnModule(
      "HMRClient",
      "setup",
      folly::dynamic::array("thinpane", std::string(path), std::string(host), port, isEnabled));
}

void Instance::open_window(int32_t window, const WindowMetrics& metrics) const {
  state_->fabric->open(window, metrics);
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter",
      "emit",
      folly::dynamic::array("windowResized", window, toWindowSize(metrics)));
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter", "emit", folly::dynamic::array("windowOpened", window));
}

void Instance::close_window(int32_t window) const {
  state_->fabric->close(window);
}

void Instance::resize(int32_t window, const WindowMetrics& metrics) const {
  if (window == kMainWindow) {
    state_->metrics = metrics;
    state_->dimensions->set(metrics);
    state_->react->callFunctionOnModule(
        "RCTDeviceEventEmitter",
        "emit",
        folly::dynamic::array("didUpdateDimensions", state_->dimensions->get()));
  } else {
    state_->react->callFunctionOnModule(
        "RCTDeviceEventEmitter",
        "emit",
        folly::dynamic::array("windowResized", window, toWindowSize(metrics)));
  }
  state_->fabric->resize(window, metrics);
}

void Instance::set_visible(bool isVisible) const {
  state_->environment->setVisible(isVisible);
}

void Instance::finish() const {
  state_->thread->whenIdle([events = state_->events] { (*events)->finished(); });
}

void Instance::set_focused(bool isFocused) const {
  state_->environment->setFocused(isFocused);
}

void Instance::set_preferences(const Preferences& preferences) const {
  state_->environment->setPreferences(preferences);
  if (setSystemColors(preferences)) {
    state_->fabric->recolor();
  }
}

void Instance::set_assisted(bool isAssisted) const {
  state_->environment->setAssisted(isAssisted);
}

void Instance::set_window_state(int32_t window, const WindowState& state) const {
  state_->environment->setWindowState(window, state);
}

void Instance::take_transaction(int32_t window, Transaction& transaction) const {
  state_->fabric->takeTransaction(window, transaction);
}

rust::Vec<int32_t> Instance::reading_order(int32_t window) const {
  return state_->fabric->readingOrder(window);
}

void Instance::touch(const Touch& touch) const {
  state_->fabric->touch(touch);
}

void Instance::pointer(const PointerEvent& event) const {
  state_->fabric->pointer(event);
}

int32_t Instance::scroll_blocker() const {
  return state_->fabric->scrollBlocker();
}

void Instance::focus_changed(int32_t tag, bool isFocused) const {
  state_->fabric->focusChanged(tag, isFocused);
}

void Instance::copy_rows(int32_t list, const SelectedRows& rows, bool isShared) const {
  state_->fabric->copyRows(list, rows, isShared);
}

void Instance::rows_unmounted(int32_t list, rust::Slice<const rust::String> ids) const {
  state_->fabric->rowsUnmounted(list, ids);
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
  // React draws what a discrete event changes before the next task. Those that go through the
  // event queue can share a task.
  state_->react->getBufferedRuntimeExecutor()([id, target = state_->fabric->rootTarget()](
                                                  jsi::Runtime& runtime) {
    if (target) {
      const std::scoped_lock lock(react::EventEmitter::DispatchMutex());
      target->retain(runtime);
    }
    SCOPE_EXIT {
      if (target) {
        target->release(runtime);
      }
    };
    react::UIManagerBinding::getBinding(runtime)->dispatchEvent(
        runtime,
        target.get(),
        "shortcutPressed",
        react::ReactEventPriority::Discrete,
        react::DynamicEventPayload(folly::dynamic::object("id", id)),
        react::HighResTimeStamp::now());
  });
}

void Instance::window_focused(int32_t window) const {
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter", "emit", folly::dynamic::array("windowFocused", window));
}

void Instance::ask_to_close(int32_t window) const {
  state_->react->callFunctionOnModule(
      "RCTDeviceEventEmitter", "emit", folly::dynamic::array("windowCloseRequested", window));
}

void Instance::text_input(int32_t tag, const TextInputEvent& event) const {
  state_->fabric->textInput(tag, event);
}

void Instance::pasted(int32_t tag, const Paste& paste) const {
  state_->fabric->pasted(tag, paste);
}

void Instance::drag(const DragEvent& event) const {
  state_->fabric->drag(event, state_->blobs);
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

void Instance::pulled(int32_t tag, float distance, bool is_over) const {
  state_->fabric->pulled(tag, distance, is_over);
}

void Instance::image_loading(int32_t tag) const {
  state_->fabric->imageLoading(tag);
}

void Instance::image_progressed(int32_t tag, uint64_t loaded, uint64_t total) const {
  state_->fabric->imageProgressed(tag, loaded, total);
}

void Instance::image_loaded(int32_t tag, rust::Str uri, uint32_t width, uint32_t height) const {
  state_->fabric->imageLoaded(tag, std::string(uri), width, height);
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
    const Preferences& preferences,
    rust::Box<AppModules> modules,
    rust::Box<AppComponents> components,
    std::shared_ptr<Debugger> debugger) {
  return std::make_unique<Instance>(
      std::move(events),
      std::move(requests),
      std::move(sockets),
      std::move(blobs),
      std::move(text_context),
      metrics,
      preferences,
      std::move(modules),
      std::move(components),
      std::move(debugger));
}

} // namespace thinpane
