#include "debugger.h"

#include <string>
#include <string_view>
#include <utility>

#include <jsinspector-modern/HostTarget.h>
#include <jsinspector-modern/InspectorPackagerConnection.h>

#include "feature_flags.h"
#include "js_strings.h"
#include "js_thread.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "socket_listener.h"

namespace thinpane {

namespace inspector = facebook::react::jsinspector_modern;

namespace {

// Whether a socket is still in use. It's only for the debugger's thread.
using IsOpen = std::shared_ptr<bool>;

// Passes what comes from Metro on to the debugger's thread.
class DebuggerListener final : public SocketListener {
 public:
  DebuggerListener(
      std::shared_ptr<JsThread> thread,
      std::weak_ptr<inspector::IWebSocketDelegate> delegate,
      IsOpen isOpen)
      : thread_(std::move(thread)), delegate_(std::move(delegate)), isOpen_(std::move(isOpen)) {}

  void opened(rust::String) override {
    tell([](auto& delegate) { delegate.didOpen(); });
  }

  void received_text(rust::String text) override {
    tell([text = std::move(text)](auto& delegate) {
      delegate.didReceiveMessage(std::string_view(text.data(), text.size()));
    });
  }

  // Metro only sends text.
  void received_data(rust::Vec<uint8_t>) override {}

  void closed(uint16_t, rust::String) override {
    tell([](auto& delegate) { delegate.didClose(); });
  }

  void failed(rust::String reason) override {
    tell([reason = std::string(reason)](auto& delegate) {
      delegate.didFailWithError(std::nullopt, reason);
    });
  }

 private:
  template <typename Tell>
  void tell(Tell tell) {
    thread_->runOnQueue([delegate = delegate_, isOpen = isOpen_, tell = std::move(tell)] {
      auto strong = delegate.lock();
      if (strong && *isOpen) {
        tell(*strong);
      }
    });
  }

  std::shared_ptr<JsThread> thread_;
  std::weak_ptr<inspector::IWebSocketDelegate> delegate_;
  IsOpen isOpen_;
};

using SharedSockets = std::shared_ptr<const rust::Box<Sockets>>;

class DebuggerSocket final : public inspector::IWebSocket {
 public:
  DebuggerSocket(SharedSockets sockets, int32_t id, IsOpen isOpen)
      : sockets_(std::move(sockets)), id_(id), isOpen_(std::move(isOpen)) {}

  ~DebuggerSocket() override {
    *isOpen_ = false;
    (*sockets_)->close(id_, 1000, "");
  }

  void send(std::string_view message) override {
    (*sockets_)->send_text(id_, rust::String::lossy(message.data(), message.size()));
  }

 private:
  SharedSockets sockets_;
  int32_t id_;
  IsOpen isOpen_;
};

class ConnectionDelegate final : public inspector::InspectorPackagerConnectionDelegate {
 public:
  ConnectionDelegate(rust::Box<Sockets> sockets, std::shared_ptr<JsThread> thread)
      : sockets_(std::make_shared<const rust::Box<Sockets>>(std::move(sockets))),
        thread_(std::move(thread)) {}

  std::unique_ptr<inspector::IWebSocket> connectWebSocket(
      const std::string& url,
      std::weak_ptr<inspector::IWebSocketDelegate> delegate) override {
    auto id = nextSocket_++;
    auto isOpen = std::make_shared<bool>(true);
    (*sockets_)->connect(
        id,
        toRust(url),
        {},
        {},
        std::make_unique<DebuggerListener>(thread_, std::move(delegate), isOpen));
    return std::make_unique<DebuggerSocket>(sockets_, id, std::move(isOpen));
  }

  void scheduleCallback(std::function<void()> callback, std::chrono::milliseconds delay) override {
    thread_->startTimer(nextTimer_++, delay, false, std::move(callback));
  }

 private:
  SharedSockets sockets_;
  std::shared_ptr<JsThread> thread_;
  int32_t nextSocket_{0};
  uint32_t nextTimer_{0};
};

// Tells Rust what the user does in DevTools.
class Delegate final : public inspector::HostTargetDelegate {
 public:
  Delegate(rust::Box<DebuggerEvents> events, rust::Str appId, rust::Str appName)
      : events_(std::move(events)), appId_(appId), appName_(appName) {}

  inspector::HostTargetMetadata getMetadata() override {
    return {
        .appDisplayName = appName_,
        .appIdentifier = appId_,
        .integrationName = "Thinpane",
    };
  }

  void onReload(const PageReloadRequest&) override {
    events_->reload_requested();
  }

  void onSetPausedInDebuggerMessage(
      const OverlaySetPausedInDebuggerMessageRequest& request) override {
    events_->paused(request.message.has_value());
  }

 private:
  rust::Box<DebuggerEvents> events_;
  std::string appId_;
  std::string appName_;
};

} // namespace

struct Debugger::State {
  State(rust::Box<DebuggerEvents> events, rust::Str appId, rust::Str appName)
      : delegate(std::move(events), appId, appName) {}

  Delegate delegate;
  std::shared_ptr<JsThread> thread = std::make_shared<JsThread>();
  // These are only used on that thread.
  std::shared_ptr<inspector::HostTarget> target;
  std::unique_ptr<inspector::InspectorPackagerConnection> connection;
  int page{0};
};

Debugger::Debugger(
    rust::Box<DebuggerEvents> events,
    rust::Box<Sockets> sockets,
    rust::Str url,
    rust::Str appId,
    rust::Str appName)
    : state_(std::make_unique<State>(std::move(events), appId, appName)) {
  setFeatureFlags();
  const auto& thread = state_->thread;
  thread->runOnQueueSync([&] {
    state_->target = inspector::HostTarget::create(
        state_->delegate, [thread = std::weak_ptr(thread)](std::function<void()>&& task) {
          if (auto strong = thread.lock()) {
            strong->runOnQueue(std::move(task));
          }
        });
    state_->page = inspector::getInspectorInstance().addPage(
        std::string(appName),
        "",
        [target = std::weak_ptr(state_->target)](
            std::unique_ptr<inspector::IRemoteConnection> remote)
            -> std::unique_ptr<inspector::ILocalConnection> {
          auto strong = target.lock();
          return strong ? strong->connect(std::move(remote)) : nullptr;
        },
        {.nativePageReloads = true});
    state_->connection = std::make_unique<inspector::InspectorPackagerConnection>(
        std::string(url),
        "",
        std::string(appId),
        std::make_unique<ConnectionDelegate>(std::move(sockets), thread));
    state_->connection->connect();
  });
}

Debugger::~Debugger() {
  state_->thread->runOnQueueSync([this] {
    state_->connection->closeQuietly();
    // This ends the sessions, which use the target.
    inspector::getInspectorInstance().removePage(state_->page);
    state_->connection = nullptr;
    state_->target = nullptr;
  });
  state_->thread->quitSynchronous();
}

void Debugger::resume() const {
  state_->target->sendCommand(inspector::HostCommand::DebuggerResume);
}

inspector::HostTarget& Debugger::target() const {
  return *state_->target;
}

JsThread& Debugger::thread() const {
  return *state_->thread;
}

std::shared_ptr<Debugger> new_debugger(
    rust::Box<DebuggerEvents> events,
    rust::Box<Sockets> sockets,
    rust::Str url,
    rust::Str app_id,
    rust::Str app_name) {
  return std::make_shared<Debugger>(
      std::move(events), std::move(sockets), url, app_id, app_name);
}

} // namespace thinpane
