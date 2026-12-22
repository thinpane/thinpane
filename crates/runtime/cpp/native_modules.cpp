#include "native_modules.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <ReactCommon/TurboModuleBinding.h>
#include <jsi/JSIDynamic.h>
#include <react/nativemodule/defaults/DefaultTurboModules.h>

#include "runtime/src/lib.rs.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

folly::dynamic toDynamic(const WindowMetrics& metrics) {
  return folly::dynamic::object(
      "window",
      folly::dynamic::object("width", metrics.width)("height", metrics.height)(
          "scale", metrics.scale)("fontScale", 1));
}

class DeviceInfo final : public react::NativeDeviceInfoCxxSpec<DeviceInfo> {
 public:
  DeviceInfo(
      std::shared_ptr<react::CallInvoker> jsInvoker, std::shared_ptr<const Dimensions> dimensions)
      : NativeDeviceInfoCxxSpec(std::move(jsInvoker)), dimensions_(std::move(dimensions)) {}

  jsi::Object getConstants(jsi::Runtime& runtime) {
    jsi::Object constants(runtime);
    constants.setProperty(
        runtime, "Dimensions", jsi::valueFromDynamic(runtime, dimensions_->get()));
    return constants;
  }

 private:
  std::shared_ptr<const Dimensions> dimensions_;
};

} // namespace

Dimensions::Dimensions(const WindowMetrics& metrics) : value_(toDynamic(metrics)) {}

void Dimensions::set(const WindowMetrics& metrics) {
  std::lock_guard lock(mutex_);
  value_ = toDynamic(metrics);
}

folly::dynamic Dimensions::get() const {
  std::lock_guard lock(mutex_);
  return value_;
}

void installNativeModules(
    jsi::Runtime& runtime,
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const Dimensions> dimensions) {
  react::TurboModuleBinding::install(
      runtime,
      [jsInvoker = std::move(jsInvoker), dimensions = std::move(dimensions)](
          jsi::Runtime&, const std::string& name) -> std::shared_ptr<react::TurboModule> {
        if (name == DeviceInfo::kModuleName) {
          return std::make_shared<DeviceInfo>(jsInvoker, dimensions);
        }
        return react::DefaultTurboModules::getTurboModule(name, jsInvoker);
      });
}

} // namespace host
