#include "selection.h"

#include <jsi/jsi.h>

#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// React Native has no spec for it to be generated from.
class Selection final : public react::TurboModule {
 public:
  Selection(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : TurboModule("ThinpaneSelection", std::move(jsInvoker)), events_(std::move(events)) {
    methodMap_["copy"] = {.argCount = 1, .invoker = copy};
    methodMap_["share"] = {.argCount = 1, .invoker = share};
  }

 private:
  static jsi::Value copy(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    auto text = arguments[0].asString(runtime).utf8(runtime);
    (*static_cast<Selection&>(module).events_)->clipboard_write_requested(toRust(text));
    return jsi::Value::undefined();
  }

  static jsi::Value share(
      jsi::Runtime& runtime, react::TurboModule& module, const jsi::Value* arguments, size_t) {
    auto text = arguments[0].asString(runtime).utf8(runtime);
    (*static_cast<Selection&>(module).events_)->clipboard_share_requested(toRust(text));
    return jsi::Value::undefined();
  }

  std::shared_ptr<const rust::Box<Events>> events_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeSelection(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events) {
  return std::make_shared<Selection>(std::move(jsInvoker), std::move(events));
}

} // namespace thinpane
