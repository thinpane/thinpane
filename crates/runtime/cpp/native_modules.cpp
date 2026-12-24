#include "native_modules.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <ReactCommon/TurboModuleBinding.h>
#include <jsi/JSIDynamic.h>
#include <react/bridging/Bridging.h>
#include <react/nativemodule/defaults/DefaultTurboModules.h>

#include "blobs.h"
#include "image_size_promise.h"
#include "networking.h"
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

class SizePromise final : public ImageSizePromise {
 public:
  using Promise = react::AsyncPromise<std::vector<double>>;

  SizePromise(std::shared_ptr<react::CallInvoker> jsInvoker, Promise promise)
      : jsInvoker_(std::move(jsInvoker)), promise_(std::move(promise)) {}

  void resolve(uint32_t width, uint32_t height) override {
    settle([width, height](Promise& promise) {
      promise.resolve({static_cast<double>(width), static_cast<double>(height)});
    });
  }

  void reject(rust::Str reason) override {
    settle([reason = std::string(reason)](Promise& promise) {
      promise.reject(react::Error(reason));
    });
  }

 private:
  // The promise has to be let go of on JavaScript's thread.
  void settle(std::function<void(Promise&)> how) {
    jsInvoker_->invokeAsync(
        [how = std::move(how), promise = std::move(promise_)]() mutable { how(promise); });
  }

  std::shared_ptr<react::CallInvoker> jsInvoker_;
  Promise promise_;
};

// What `Image` has besides the component. It can't be loaded without this.
class ImageLoader final : public react::NativeImageLoaderIOSCxxSpec<ImageLoader> {
 public:
  ImageLoader(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeImageLoaderIOSCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  jsi::Object getConstants(jsi::Runtime& runtime) {
    return jsi::Object(runtime);
  }

  SizePromise::Promise getSize(jsi::Runtime& runtime, const std::string& uri) {
    SizePromise::Promise promise(runtime, jsInvoker_);
    (*events_)->image_size_requested(
        rust::String::lossy(uri), std::make_unique<SizePromise>(jsInvoker_, promise));
    return promise;
  }

  react::AsyncPromise<jsi::Object> getSizeWithHeaders(
      jsi::Runtime& runtime, const std::string&, jsi::Object) {
    return unsupported<jsi::Object>(runtime, "Image.getSizeWithHeaders");
  }

  react::AsyncPromise<bool> prefetchImage(jsi::Runtime& runtime, const std::string&) {
    return unsupported<bool>(runtime, "Image.prefetch");
  }

  react::AsyncPromise<bool> prefetchImageWithMetadata(
      jsi::Runtime& runtime, const std::string&, const std::string&, double) {
    return unsupported<bool>(runtime, "Image.prefetchWithMetadata");
  }

  react::AsyncPromise<jsi::Object> queryCache(jsi::Runtime& runtime, const jsi::Array&) {
    return unsupported<jsi::Object>(runtime, "Image.queryCache");
  }

 private:
  template <typename T>
  react::AsyncPromise<T> unsupported(jsi::Runtime& runtime, const std::string& name) {
    react::AsyncPromise<T> promise(runtime, jsInvoker_);
    promise.reject(react::Error(name + " isn't supported yet."));
    return promise;
  }

  std::shared_ptr<const rust::Box<Events>> events_;
};

// Images that came with the script are found next to it.
class SourceCode final : public react::NativeSourceCodeCxxSpec<SourceCode> {
 public:
  SourceCode(
      std::shared_ptr<react::CallInvoker> jsInvoker, std::shared_ptr<const std::string> scriptUrl)
      : NativeSourceCodeCxxSpec(std::move(jsInvoker)), scriptUrl_(std::move(scriptUrl)) {}

  jsi::Object getConstants(jsi::Runtime& runtime) {
    jsi::Object constants(runtime);
    constants.setProperty(runtime, "scriptURL", *scriptUrl_);
    return constants;
  }

 private:
  std::shared_ptr<const std::string> scriptUrl_;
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
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const rust::Box<Requests>> requests,
    std::shared_ptr<const Dimensions> dimensions,
    std::shared_ptr<const std::string> scriptUrl) {
  react::TurboModuleBinding::install(
      runtime,
      [jsInvoker = std::move(jsInvoker),
       events = std::move(events),
       requests = std::move(requests),
       dimensions = std::move(dimensions),
       scriptUrl = std::move(scriptUrl),
       blobs = std::make_shared<const rust::Box<Blobs>>(new_blobs())](
          jsi::Runtime& runtime, const std::string& name) -> std::shared_ptr<react::TurboModule> {
        if (name == DeviceInfo::kModuleName) {
          return std::make_shared<DeviceInfo>(jsInvoker, dimensions);
        }
        if (name == ImageLoader::kModuleName) {
          return std::make_shared<ImageLoader>(jsInvoker, events);
        }
        if (name == "BlobModule") {
          return makeBlobModule(runtime, jsInvoker, blobs);
        }
        if (name == "FileReaderModule") {
          return makeFileReader(jsInvoker, blobs);
        }
        if (name == "Networking") {
          return makeNetworking(jsInvoker, requests, blobs);
        }
        if (name == SourceCode::kModuleName) {
          return std::make_shared<SourceCode>(jsInvoker, scriptUrl);
        }
        return react::DefaultTurboModules::getTurboModule(name, jsInvoker);
      });
}

} // namespace host
