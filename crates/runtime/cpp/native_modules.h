#pragma once

#include <memory>
#include <mutex>
#include <string>

#include <ReactCommon/CallInvoker.h>
#include <folly/dynamic.h>
#include <jsi/jsi.h>

#include "blobs.h"
#include "rust/cxx.h"

namespace thinpane {

class Environment;
class JsThread;
struct AppModules;
struct Events;
struct Requests;
struct WebSockets;
struct WindowMetrics;

// The main window's size as JavaScript's `Dimensions` knows it. JavaScript reads it
// once from its own thread, then follows `didUpdateDimensions` events.
class Dimensions {
 public:
  explicit Dimensions(const WindowMetrics& metrics);

  void set(const WindowMetrics& metrics);
  folly::dynamic get() const;

 private:
  mutable std::mutex mutex_;
  folly::dynamic value_;
};

// The size of a window as `useWindowDimensions` gives it.
folly::dynamic toWindowSize(const WindowMetrics& metrics);

// Makes the native modules available to JavaScript, first those of the app. `scriptUrl`
// is where the app's script is from, and only used on JavaScript's thread.
void installNativeModules(
    facebook::jsi::Runtime& runtime,
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const rust::Box<Requests>> requests,
    std::shared_ptr<const WebSockets> webSockets,
    SharedBlobs blobs,
    std::shared_ptr<const Dimensions> dimensions,
    std::shared_ptr<Environment> environment,
    std::shared_ptr<const std::string> scriptUrl,
    std::shared_ptr<const rust::Box<AppModules>> appModules,
    std::weak_ptr<JsThread> thread);

} // namespace thinpane
