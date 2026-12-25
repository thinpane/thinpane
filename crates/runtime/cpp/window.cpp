#include "window.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <jsi/jsi.h>

#include "environment.h"
#include "js_strings.h"
#include "runtime/src/bridge.rs.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// React Native has no spec for it to be generated from.
class Window final : public react::TurboModule {
 public:
  Window(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events,
      std::shared_ptr<const Environment> environment)
      : TurboModule("Window", std::move(jsInvoker)),
        events_(std::move(events)),
        environment_(std::move(environment)) {
    methodMap_["setTitle"] = {.argCount = 1, .invoker = setTitle};
    methodMap_["askBeforeClosing"] = {.argCount = 1, .invoker = askBeforeClosing};
    methodMap_["asked"] = {.argCount = 0, .invoker = asked};
    methodMap_["getState"] = {.argCount = 0, .invoker = getState};
    methodMap_["minimize"] = {.argCount = 0, .invoker = minimize};
    methodMap_["setMaximized"] = {.argCount = 1, .invoker = setMaximized};
    methodMap_["setFullScreen"] = {.argCount = 1, .invoker = setFullScreen};
  }

 private:
  static jsi::Value setTitle(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    const auto isChosen = !arguments[0].isNull();
    events(module).window_title_chosen(
        isChosen, isChosen ? toRust(arguments[0].asString(runtime).utf8(runtime)) : rust::String());
    return jsi::Value::undefined();
  }

  static jsi::Value askBeforeClosing(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_asks_before_closing(arguments[0].asBool());
    return jsi::Value::undefined();
  }

  static jsi::Value asked(jsi::Runtime&, react::TurboModule& module, const jsi::Value*, size_t) {
    events(module).window_asked();
    return jsi::Value::undefined();
  }

  static jsi::Value getState(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value*, size_t) {
    return static_cast<Window&>(module).environment_->windowState(runtime);
  }

  static jsi::Value minimize(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value*, size_t) {
    events(module).window_minimize_requested();
    return jsi::Value::undefined();
  }

  static jsi::Value setMaximized(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_maximize_requested(arguments[0].asBool());
    return jsi::Value::undefined();
  }

  static jsi::Value setFullScreen(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_full_screen_requested(arguments[0].asBool());
    return jsi::Value::undefined();
  }

  static const Events& events(react::TurboModule& module) {
    return **static_cast<Window&>(module).events_;
  }

  std::shared_ptr<const rust::Box<Events>> events_;
  std::shared_ptr<const Environment> environment_;
};

class DeviceEventManager final : public react::NativeDeviceEventManagerCxxSpec<DeviceEventManager> {
 public:
  DeviceEventManager(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeDeviceEventManagerCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  // What `BackHandler.exitApp` calls.
  void invokeDefaultBackPressHandler(jsi::Runtime&) {
    (*events_)->window_close_requested();
  }

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeWindow(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const Environment> environment) {
  return std::make_shared<Window>(
      std::move(jsInvoker), std::move(events), std::move(environment));
}

std::shared_ptr<react::TurboModule> makeDeviceEventManager(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events) {
  return std::make_shared<DeviceEventManager>(std::move(jsInvoker), std::move(events));
}

} // namespace host
