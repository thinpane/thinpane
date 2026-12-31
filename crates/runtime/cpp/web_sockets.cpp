#include "web_sockets.h"

#include <optional>
#include <string>
#include <vector>

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/Bridging.h>

#include "device_events.h"
#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "socket_listener.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// Sends the events that `WebSocket` in JavaScript listens to. Each has the
// socket's id.
class SocketEvents final : public SocketListener {
 public:
  SocketEvents(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<std::unordered_set<int32_t>> withBlobs,
      SharedBlobs blobs,
      int32_t id)
      : jsInvoker_(std::move(jsInvoker)),
        withBlobs_(std::move(withBlobs)),
        blobs_(std::move(blobs)),
        id_(id) {}

  void opened(rust::String protocol) override {
    emit(
        "websocketOpen",
        [protocol = std::move(protocol)](jsi::Runtime& runtime, jsi::Object& event) {
          event.setProperty(runtime, "protocol", toJs(runtime, protocol));
        });
  }

  void received_text(rust::String text) override {
    emit("websocketMessage", [text = std::move(text)](jsi::Runtime& runtime, jsi::Object& event) {
      event.setProperty(runtime, "type", "text");
      event.setProperty(runtime, "data", toJs(runtime, text));
    });
  }

  void received_data(rust::Vec<uint8_t> data) override {
    // The app can choose blobs until the message gets to it.
    emit(
        "websocketMessage",
        [id = id_, withBlobs = withBlobs_, blobs = blobs_, data = std::move(data)](
            jsi::Runtime& runtime, jsi::Object& event) mutable {
          if (withBlobs->contains(id)) {
            event.setProperty(runtime, "type", "blob");
            event.setProperty(
                runtime, "data", storeBlob(runtime, blobs, std::move(data), {}));
          } else {
            event.setProperty(runtime, "type", "binary");
            event.setProperty(
                runtime,
                "data",
                toJs(runtime, encode_base64({data.data(), data.size()})));
          }
        });
  }

  void closed(uint16_t code, rust::String reason) override {
    emit(
        "websocketClosed",
        [code, reason = std::move(reason)](jsi::Runtime& runtime, jsi::Object& event) {
          event.setProperty(runtime, "code", int{code});
          event.setProperty(runtime, "reason", toJs(runtime, reason));
        });
    forget();
  }

  void failed(rust::String reason) override {
    emit(
        "websocketFailed",
        [reason = std::move(reason)](jsi::Runtime& runtime, jsi::Object& event) {
          event.setProperty(runtime, "message", toJs(runtime, reason));
        });
    forget();
  }

 private:
  template <typename Fill>
  void emit(const char* name, Fill fill) {
    jsInvoker_->invokeAsync(
        [name, id = id_, fill = std::move(fill)](jsi::Runtime& runtime) mutable {
          jsi::Object event(runtime);
          event.setProperty(runtime, "id", id);
          fill(runtime, event);
          emitDeviceEvent(runtime, name, std::move(event));
        });
  }

  void forget() {
    jsInvoker_->invokeAsync(
        [withBlobs = withBlobs_, id = id_] { withBlobs->erase(id); });
  }

  std::shared_ptr<react::CallInvoker> jsInvoker_;
  std::shared_ptr<std::unordered_set<int32_t>> withBlobs_;
  SharedBlobs blobs_;
  int32_t id_;
};

class WebSocketModule final : public react::NativeWebSocketModuleCxxSpec<WebSocketModule> {
 public:
  WebSocketModule(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const WebSockets> webSockets,
      SharedBlobs blobs)
      : NativeWebSocketModuleCxxSpec(std::move(jsInvoker)),
        webSockets_(std::move(webSockets)),
        blobs_(std::move(blobs)) {}

  void connect(
      jsi::Runtime& runtime,
      const std::string& url,
      const std::optional<std::vector<std::string>>& protocols,
      jsi::Object options,
      double socketId) {
    rust::Vec<rust::String> converted;
    for (const auto& protocol : protocols.value_or(std::vector<std::string>{})) {
      converted.push_back(toRust(protocol));
    }
    auto id = static_cast<int32_t>(socketId);
    sockets().connect(
        id,
        toRust(url),
        std::move(converted),
        toHeaders(runtime, options.getProperty(runtime, "headers")),
        std::make_unique<SocketEvents>(jsInvoker_, webSockets_->withBlobs, blobs_, id));
  }

  void send(jsi::Runtime&, const std::string& message, double id) {
    sockets().send_text(static_cast<int32_t>(id), toRust(message));
  }

  void sendBinary(jsi::Runtime& runtime, const std::string& data, double id) {
    try {
      sockets().send_base64(static_cast<int32_t>(id), data);
    } catch (const rust::Error& error) {
      throw jsi::JSError(runtime, error.what());
    }
  }

  void ping(jsi::Runtime&, double id) {
    sockets().ping(static_cast<int32_t>(id));
  }

  void close(jsi::Runtime&, double code, const std::string& reason, double id) {
    // Those that don't fit are as wrong as zero.
    auto isValid = code >= 0 && code <= UINT16_MAX;
    sockets().close(
        static_cast<int32_t>(id), isValid ? static_cast<uint16_t>(code) : 0, toRust(reason));
  }

  // Events are sent whether or not anything listens.
  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  static rust::Vec<HttpHeader> toHeaders(jsi::Runtime& runtime, const jsi::Value& value) {
    rust::Vec<HttpHeader> headers;
    if (!value.isObject()) {
      return headers;
    }
    auto object = value.getObject(runtime);
    auto names = object.getPropertyNames(runtime);
    for (size_t index = 0; index < names.size(runtime); index++) {
      auto name = names.getValueAtIndex(runtime, index).asString(runtime);
      auto header = object.getProperty(runtime, name).toString(runtime).utf8(runtime);
      headers.push_back(HttpHeader{.name = toRust(name.utf8(runtime)), .value = toRust(header)});
    }
    return headers;
  }

  const Sockets& sockets() const {
    return *webSockets_->sockets;
  }

  std::shared_ptr<const WebSockets> webSockets_;
  SharedBlobs blobs_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeWebSocketModule(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const WebSockets> webSockets,
    SharedBlobs blobs) {
  return std::make_shared<WebSocketModule>(
      std::move(jsInvoker), std::move(webSockets), std::move(blobs));
}

} // namespace thinpane
