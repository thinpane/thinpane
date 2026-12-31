#include "window.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <jsi/jsi.h>

#include "environment.h"
#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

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
      : TurboModule("ThinpaneWindow", std::move(jsInvoker)),
        events_(std::move(events)),
        environment_(std::move(environment)) {
    // The first argument is the window, except for `getState`.
    methodMap_["open"] = {.argCount = 7, .invoker = open};
    methodMap_["close"] = {.argCount = 1, .invoker = close};
    methodMap_["setTitle"] = {.argCount = 2, .invoker = setTitle};
    methodMap_["askBeforeClosing"] = {.argCount = 2, .invoker = askBeforeClosing};
    methodMap_["asked"] = {.argCount = 1, .invoker = asked};
    methodMap_["getState"] = {.argCount = 0, .invoker = getState};
    methodMap_["minimize"] = {.argCount = 1, .invoker = minimize};
    methodMap_["setMaximized"] = {.argCount = 2, .invoker = setMaximized};
    methodMap_["setFullScreen"] = {.argCount = 2, .invoker = setFullScreen};
    methodMap_["pressTitleBar"] = {.argCount = 1, .invoker = pressTitleBar};
    methodMap_["showMenu"] = {.argCount = 1, .invoker = showMenu};
  }

 private:
  static jsi::Value open(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    const auto length = [&](size_t index) { return static_cast<float>(arguments[index].asNumber()); };
    events(module).window_open_requested(
        toWindow(arguments),
        !arguments[1].isNull(),
        toTitle(runtime, arguments[1]),
        WindowShape{
            .width = length(2),
            .height = length(3),
            .min_width = length(4),
            .min_height = length(5),
            .has_custom_title_bar = arguments[6].asBool(),
        });
    return jsi::Value::undefined();
  }

  static jsi::Value close(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_close_requested(toWindow(arguments));
    return jsi::Value::undefined();
  }

  static jsi::Value setTitle(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_title_chosen(
        toWindow(arguments), !arguments[1].isNull(), toTitle(runtime, arguments[1]));
    return jsi::Value::undefined();
  }

  static jsi::Value askBeforeClosing(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_asks_before_closing(toWindow(arguments), arguments[1].asBool());
    return jsi::Value::undefined();
  }

  static jsi::Value asked(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_asked(toWindow(arguments));
    return jsi::Value::undefined();
  }

  static jsi::Value getState(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value*, size_t) {
    return static_cast<Window&>(module).environment_->windowState(runtime);
  }

  static jsi::Value minimize(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_minimize_requested(toWindow(arguments));
    return jsi::Value::undefined();
  }

  static jsi::Value setMaximized(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_maximize_requested(toWindow(arguments), arguments[1].asBool());
    return jsi::Value::undefined();
  }

  static jsi::Value setFullScreen(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_full_screen_requested(toWindow(arguments), arguments[1].asBool());
    return jsi::Value::undefined();
  }

  static jsi::Value pressTitleBar(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_title_bar_pressed(toWindow(arguments));
    return jsi::Value::undefined();
  }

  static jsi::Value showMenu(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    events(module).window_menu_requested(toWindow(arguments));
    return jsi::Value::undefined();
  }

  static int32_t toWindow(const jsi::Value* arguments) {
    return static_cast<int32_t>(arguments[0].asNumber());
  }

  // Null is none.
  static rust::String toTitle(jsi::Runtime& runtime, const jsi::Value& title) {
    return title.isNull() ? rust::String() : toRust(title.asString(runtime).utf8(runtime));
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
    (*events_)->window_close_requested(kMainWindow);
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

} // namespace thinpane
