#include "native_modules.h"

#include <map>
#include <type_traits>
#include <unordered_map>

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <ReactCommon/TurboModuleBinding.h>
#include <jsi/JSIDynamic.h>
#include <react/bridging/Bridging.h>
#include <react/nativemodule/defaults/DefaultTurboModules.h>

#include "app_modules.h"
#include "environment.h"
#include "js_strings.h"
#include "networking.h"
#include "promises.h"
#include "runtime/src/bridge.rs.h"
#include "settler.h"
#include "selection.h"
#include "shortcuts.h"
#include "web_sockets.h"
#include "window.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

folly::dynamic toDynamic(const WindowMetrics& metrics) {
  auto toDisplay = [&](float width, float height) {
    return folly::dynamic::object("width", width)("height", height)("scale", metrics.scale)(
        "fontScale", metrics.font_scale);
  };
  return folly::dynamic::object("window", toDisplay(metrics.width, metrics.height))(
      "screen", toDisplay(metrics.screen_width, metrics.screen_height));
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

// `getSize` and `getSizeWithHeaders` return it in different ways.
using SizeArray = std::vector<double>;
using SizeObject = std::map<std::string, double>;

template <typename Size>
class SizePromise final : public ImageSizePromise {
 public:
  explicit SizePromise(Settler<Size> settler) : settler_(std::move(settler)) {}

  void resolve(uint32_t width, uint32_t height) override {
    if constexpr (std::is_same_v<Size, SizeArray>) {
      settler_.resolve({static_cast<double>(width), static_cast<double>(height)});
    } else {
      settler_.resolve({{"width", width}, {"height", height}});
    }
  }

  void reject(rust::Str reason) override {
    settler_.reject(reason);
  }

 private:
  Settler<Size> settler_;
};

// Where each image is.
using CachedImages = std::map<std::string, std::string>;

class QueryPromise final : public ImageQueryPromise {
 public:
  explicit QueryPromise(Settler<CachedImages> settler) : settler_(std::move(settler)) {}

  void resolve(rust::Vec<CachedImage> images) override {
    CachedImages result;
    for (const auto& image : images) {
      result[std::string(image.uri)] = !image.is_in_memory ? "disk"
          : image.is_on_disk                                 ? "disk/memory"
                                                             : "memory";
    }
    settler_.resolve(std::move(result));
  }

 private:
  Settler<CachedImages> settler_;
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

  react::AsyncPromise<SizeArray> getSize(jsi::Runtime& runtime, const std::string& uri) {
    return measure<SizeArray>(runtime, uri, {});
  }

  react::AsyncPromise<SizeObject> getSizeWithHeaders(
      jsi::Runtime& runtime,
      const std::string& uri,
      const std::map<std::string, std::string>& headers) {
    return measure<SizeObject>(runtime, uri, headers);
  }

  react::AsyncPromise<bool> prefetchImage(jsi::Runtime& runtime, const std::string& uri) {
    react::AsyncPromise<bool> promise(runtime, jsInvoker_);
    (*events_)->image_prefetch_requested(
        toSource(uri), std::make_unique<BooleanSettler>(Settler(jsInvoker_, promise)));
    return promise;
  }

  // The rest is for apps that say who downloads what.
  react::AsyncPromise<bool> prefetchImageWithMetadata(
      jsi::Runtime& runtime, const std::string& uri, const std::string&, double) {
    return prefetchImage(runtime, uri);
  }

  react::AsyncPromise<CachedImages> queryCache(
      jsi::Runtime& runtime, const std::vector<std::string>& uris) {
    rust::Vec<rust::String> converted;
    for (const auto& uri : uris) {
      converted.push_back(toRust(uri));
    }
    react::AsyncPromise<CachedImages> promise(runtime, jsInvoker_);
    (*events_)->image_query_requested(
        std::move(converted), std::make_unique<QueryPromise>(Settler(jsInvoker_, promise)));
    return promise;
  }

 private:
  static ImageSource toSource(const std::string& uri) {
    return {
        .uri = toRust(uri),
        .method = {},
        .headers = {},
        .body = {},
        .cache = CacheMode::Default,
    };
  }

  template <typename Size>
  react::AsyncPromise<Size> measure(
      jsi::Runtime& runtime,
      const std::string& uri,
      const std::map<std::string, std::string>& headers) {
    auto source = toSource(uri);
    // They're in alphabetical order already.
    for (const auto& [name, value] : headers) {
      source.headers.push_back(HttpHeader{.name = toRust(name), .value = toRust(value)});
    }
    react::AsyncPromise<Size> promise(runtime, jsInvoker_);
    (*events_)->image_size_requested(
        std::move(source), std::make_unique<SizePromise<Size>>(Settler(jsInvoker_, promise)));
    return promise;
  }

  std::shared_ptr<const rust::Box<Events>> events_;
};

class TextSettler final : public TextPromise {
 public:
  explicit TextSettler(Settler<std::string> settler) : settler_(std::move(settler)) {}

  void resolve(rust::Str text) override {
    settler_.resolve(std::string(text));
  }

 private:
  Settler<std::string> settler_;
};

class Clipboard final : public react::NativeClipboardCxxSpec<Clipboard> {
 public:
  Clipboard(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeClipboardCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  jsi::Object getConstants(jsi::Runtime& runtime) {
    return jsi::Object(runtime);
  }

  react::AsyncPromise<std::string> getString(jsi::Runtime& runtime) {
    react::AsyncPromise<std::string> promise(runtime, jsInvoker_);
    (*events_)->clipboard_read_requested(
        std::make_unique<TextSettler>(Settler(jsInvoker_, promise)));
    return promise;
  }

  void setString(jsi::Runtime&, const std::string& text) {
    (*events_)->clipboard_write_requested(toRust(text));
  }

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
};

// React Native only uses this in development mode.
class DevSettings final : public react::NativeDevSettingsCxxSpec<DevSettings> {
 public:
  DevSettings(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeDevSettingsCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  void reload(jsi::Runtime&) {
    (*events_)->reload_requested();
  }

  void reloadWithReason(jsi::Runtime&, const std::string&) {
    (*events_)->reload_requested();
  }

  // There's no menu or inspector.
  void addMenuItem(jsi::Runtime&, const std::string&) {}
  void openDebugger(jsi::Runtime&) {}
  void toggleElementInspector(jsi::Runtime&) {}
  void setIsShakeToShowDevMenuEnabled(jsi::Runtime&, bool) {}
  void setHotLoadingEnabled(jsi::Runtime&, bool) {}
  void setProfilingEnabled(jsi::Runtime&, bool) {}
  void onFastRefresh(jsi::Runtime&) {}
  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
};

// Shows errors in the window. It's asked for once there's one to show.
class LogBox final : public react::NativeLogBoxCxxSpec<LogBox> {
 public:
  LogBox(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeLogBoxCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  void show(jsi::Runtime&) {
    (*events_)->errors_requested();
  }

  // It hides by itself, in `LogBoxInspectorContainer.js`.
  void hide(jsi::Runtime&) {}

 private:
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

folly::dynamic toWindowSize(const WindowMetrics& metrics) {
  return toDynamic(metrics)["window"];
}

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
    std::shared_ptr<const WebSockets> webSockets,
    SharedBlobs blobs,
    std::shared_ptr<const Dimensions> dimensions,
    std::shared_ptr<Environment> environment,
    std::shared_ptr<const std::string> scriptUrl,
    std::shared_ptr<const rust::Box<AppModules>> appModules,
    std::weak_ptr<JsThread> thread) {
  auto make = [jsInvoker = std::move(jsInvoker),
               events = std::move(events),
               requests = std::move(requests),
               webSockets = std::move(webSockets),
               blobs = std::move(blobs),
               dimensions = std::move(dimensions),
               environment = std::move(environment),
               scriptUrl = std::move(scriptUrl),
               appModules = std::move(appModules),
               thread = std::move(thread)](
                  jsi::Runtime& runtime,
                  const std::string& name) -> std::shared_ptr<react::TurboModule> {
    if ((*appModules)->has(name)) {
      return makeAppModule(name, jsInvoker, appModules, thread);
    }
    if (name == Clipboard::kModuleName) {
      return std::make_shared<Clipboard>(jsInvoker, events);
    }
    if (name == DeviceInfo::kModuleName) {
      return std::make_shared<DeviceInfo>(jsInvoker, dimensions);
    }
    if (name == DevSettings::kModuleName) {
      return std::make_shared<DevSettings>(jsInvoker, events);
    }
    if (name == ImageLoader::kModuleName) {
      return std::make_shared<ImageLoader>(jsInvoker, events);
    }
    if (name == LogBox::kModuleName) {
      return std::make_shared<LogBox>(jsInvoker, events);
    }
    if (name == "AccessibilityManager") {
      return makeAccessibilityManager(jsInvoker, events, environment);
    }
    if (name == "Appearance") {
      return makeAppearance(jsInvoker, events, environment);
    }
    if (name == "AppState") {
      return makeAppState(jsInvoker, environment);
    }
    if (name == "BlobModule") {
      return makeBlobModule(runtime, jsInvoker, blobs, webSockets);
    }
    if (name == "DeviceEventManager") {
      return makeDeviceEventManager(jsInvoker, events);
    }
    if (name == "FileReaderModule") {
      return makeFileReader(jsInvoker, blobs);
    }
    if (name == "LinkingManager") {
      return makeLinking(jsInvoker, events);
    }
    if (name == "Networking") {
      return makeNetworking(jsInvoker, requests, blobs, thread);
    }
    if (name == "Selection") {
      return makeSelection(jsInvoker, events);
    }
    if (name == "Shortcuts") {
      return makeShortcuts(jsInvoker, events);
    }
    if (name == SourceCode::kModuleName) {
      return std::make_shared<SourceCode>(jsInvoker, scriptUrl);
    }
    if (name == "WebSocketModule") {
      return makeWebSocketModule(jsInvoker, webSockets, blobs);
    }
    if (name == "Window") {
      return makeWindow(jsInvoker, events, environment);
    }
    return react::DefaultTurboModules::getTurboModule(name, jsInvoker);
  };
  // JavaScript can use a module's functions for as long as it runs.
  react::TurboModuleBinding::install(
      runtime,
      [make = std::move(make),
       modules = std::unordered_map<std::string, std::shared_ptr<react::TurboModule>>()](
          jsi::Runtime& runtime, const std::string& name) mutable {
        auto& module = modules[name];
        if (!module) {
          module = make(runtime, name);
        }
        return module;
      });
}

} // namespace host
