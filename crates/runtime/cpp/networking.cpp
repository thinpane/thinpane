#include "networking.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/Bridging.h>

#include "js_strings.h"
#include "network_response.h"
#include "runtime/src/lib.rs.h"

namespace host {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// Sends the events that `RCTNetworking` in JavaScript listens to. Their only
// argument is an array that starts with the request's id.
class ResponseEvents final : public NetworkResponse {
 public:
  ResponseEvents(
      std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs, int32_t requestId)
      : jsInvoker_(std::move(jsInvoker)), blobs_(std::move(blobs)), requestId_(requestId) {}

  void started(uint16_t status, rust::String url, rust::Vec<HttpHeader> headers) override {
    emit(
        "didReceiveNetworkResponse",
        [status, url = std::move(url), headers = std::move(headers)](
            jsi::Runtime& runtime, int32_t requestId) {
          jsi::Object jsHeaders(runtime);
          for (const auto& header : headers) {
            jsHeaders.setProperty(
                runtime,
                jsi::PropNameID::forString(runtime, toJs(runtime, header.name)),
                toJs(runtime, header.value));
          }
          return jsi::Array::createWithElements(
              runtime, requestId, int{status}, std::move(jsHeaders), toJs(runtime, url));
        });
  }

  void received(rust::String data) override {
    emit(
        "didReceiveNetworkData",
        [data = std::move(data)](jsi::Runtime& runtime, int32_t requestId) {
          return jsi::Array::createWithElements(runtime, requestId, toJs(runtime, data));
        });
  }

  void received_blob(rust::Vec<uint8_t> data, rust::String type) override {
    emit(
        "didReceiveNetworkData",
        [blobs = blobs_, data = std::move(data), type = std::move(type)](
            jsi::Runtime& runtime, int32_t requestId) mutable {
          return jsi::Array::createWithElements(
              runtime, requestId, storeBlob(runtime, blobs, std::move(data), type));
        });
  }

  void received_part(rust::String text, double loaded, double total) override {
    emit(
        "didReceiveNetworkIncrementalData",
        [text = std::move(text), loaded, total](jsi::Runtime& runtime, int32_t requestId) {
          return jsi::Array::createWithElements(
              runtime, requestId, toJs(runtime, text), loaded, total);
        });
  }

  void progressed(double loaded, double total) override {
    emit(
        "didReceiveNetworkDataProgress",
        [loaded, total](jsi::Runtime& runtime, int32_t requestId) {
          return jsi::Array::createWithElements(runtime, requestId, loaded, total);
        });
  }

  void completed() override {
    emit("didCompleteNetworkResponse", [](jsi::Runtime& runtime, int32_t requestId) {
      return jsi::Array::createWithElements(runtime, requestId, nullptr);
    });
  }

  void failed(rust::String reason, bool timedOut) override {
    emit(
        "didCompleteNetworkResponse",
        [reason = std::move(reason), timedOut](jsi::Runtime& runtime, int32_t requestId) {
          return jsi::Array::createWithElements(
              runtime, requestId, toJs(runtime, reason), timedOut);
        });
  }

 private:
  template <typename MakeArguments>
  void emit(const char* event, MakeArguments makeArguments) {
    jsInvoker_->invokeAsync([event, requestId = requestId_, makeArguments = std::move(makeArguments)](
                                jsi::Runtime& runtime) mutable {
      // Missing until JavaScript has set up React Native.
      auto emitter = runtime.global().getProperty(runtime, "__rctDeviceEventEmitter");
      if (emitter.isObject()) {
        auto object = emitter.getObject(runtime);
        object.getPropertyAsFunction(runtime, "emit")
            .callWithThis(runtime, object, event, makeArguments(runtime, requestId));
      }
    });
  }

  std::shared_ptr<react::CallInvoker> jsInvoker_;
  SharedBlobs blobs_;
  int32_t requestId_;
};

ResponseKind toResponseKind(const std::string& type) {
  if (type == "blob") {
    return ResponseKind::Blob;
  }
  return type == "base64" ? ResponseKind::Base64 : ResponseKind::Text;
}

RequestBody toBody(jsi::Runtime& runtime, const jsi::Object& data) {
  if (auto text = data.getProperty(runtime, "string"); text.isString()) {
    return {.kind = BodyKind::Text, .data = toRust(text.getString(runtime).utf8(runtime))};
  }
  if (auto base64 = data.getProperty(runtime, "base64"); base64.isString()) {
    return {.kind = BodyKind::Base64, .data = toRust(base64.getString(runtime).utf8(runtime))};
  }
  for (const auto* unsupported : {"blob", "formData", "uri"}) {
    if (data.hasProperty(runtime, unsupported)) {
      throw jsi::JSError(
          runtime, std::string("Requests can't send `") + unsupported + "` data yet.");
    }
  }
  return {.kind = BodyKind::None, .data = {}};
}

class Networking final : public react::NativeNetworkingAndroidCxxSpec<Networking> {
 public:
  Networking(std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs)
      : NativeNetworkingAndroidCxxSpec(std::move(jsInvoker)),
        blobs_(std::move(blobs)),
        requests_(new_requests()) {}

  void sendRequest(
      jsi::Runtime& runtime,
      const std::string& method,
      const std::string& url,
      double requestId,
      const std::vector<std::vector<std::string>>& headers,
      jsi::Object data,
      const std::string& responseType,
      bool useIncrementalUpdates,
      double timeout,
      bool withCredentials) {
    HttpRequest request{
        .method = toRust(method),
        .url = toRust(url),
        .headers = {},
        .body = toBody(runtime, data),
        .timeout_ms = timeout,
        .uses_cookies = withCredentials,
        .response_kind = toResponseKind(responseType),
        .reports_progress = useIncrementalUpdates,
    };
    for (const auto& header : headers) {
      request.headers.push_back(
          HttpHeader{.name = toRust(header.at(0)), .value = toRust(header.at(1))});
    }
    auto id = static_cast<int32_t>(requestId);
    requests_->send(
        id, std::move(request), std::make_unique<ResponseEvents>(jsInvoker_, blobs_, id));
  }

  void abortRequest(jsi::Runtime&, double requestId) {
    requests_->cancel(static_cast<int32_t>(requestId));
  }

  void clearCookies(jsi::Runtime&, const react::AsyncCallback<bool>& callback) {
    callback(requests_->clear_cookies());
  }

  // Events are sent whether or not anything listens.
  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  SharedBlobs blobs_;
  rust::Box<Requests> requests_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeNetworking(
    std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs) {
  return std::make_shared<Networking>(std::move(jsInvoker), std::move(blobs));
}

} // namespace host
