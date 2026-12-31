#include "shortcuts.h"

#include <jsi/jsi.h>

#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// React Native has no spec for it to be generated from.
class Shortcuts final : public react::TurboModule {
 public:
  Shortcuts(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : TurboModule("ThinpaneShortcuts", std::move(jsInvoker)), events_(std::move(events)) {
    methodMap_["add"] = {.argCount = 5, .invoker = add};
    methodMap_["remove"] = {.argCount = 2, .invoker = remove};
  }

 private:
  static jsi::Value add(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    auto window = static_cast<int32_t>(arguments[0].asNumber());
    auto id = static_cast<int32_t>(arguments[1].asNumber());
    auto keys = arguments[2].asString(runtime).utf8(runtime);
    ShortcutOptions options{
        .while_typing = arguments[3].asBool(),
        .repeats = arguments[4].asBool(),
    };
    try {
      (*static_cast<Shortcuts&>(module).events_)
          ->add_shortcut(window, id, toRust(keys), options);
    } catch (const rust::Error& error) {
      throw jsi::JSError(runtime, error.what());
    }
    return jsi::Value::undefined();
  }

  static jsi::Value remove(
      jsi::Runtime&, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    auto window = static_cast<int32_t>(arguments[0].asNumber());
    auto id = static_cast<int32_t>(arguments[1].asNumber());
    (*static_cast<Shortcuts&>(module).events_)->remove_shortcut(window, id);
    return jsi::Value::undefined();
  }

  std::shared_ptr<const rust::Box<Events>> events_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeShortcuts(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events) {
  return std::make_shared<Shortcuts>(std::move(jsInvoker), std::move(events));
}

} // namespace thinpane
