#include "networking.h"

#include <optional>

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/Bridging.h>

#include "device_events.h"
#include "js_strings.h"
#include "js_thread.h"
#include "network_response.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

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

  // The app doesn't end before the request does.
  void holdApp(std::weak_ptr<JsThread> thread) {
    work_.emplace(std::move(thread));
  }

  void sent(double sent, double total) override {
    emit("didSendNetworkData", [sent, total](jsi::Runtime& runtime, int32_t requestId) {
      return jsi::Array::createWithElements(runtime, requestId, sent, total);
    });
  }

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
      emitDeviceEvent(runtime, event, makeArguments(runtime, requestId));
    });
  }

  std::shared_ptr<react::CallInvoker> jsInvoker_;
  SharedBlobs blobs_;
  int32_t requestId_;
  std::optional<Work> work_;
};

ResponseKind toResponseKind(const std::string& type) {
  if (type == "blob") {
    return ResponseKind::Blob;
  }
  return type == "base64" ? ResponseKind::Base64 : ResponseKind::Text;
}

BodyPart toPart(BodyKind kind, rust::String data) {
  return {.headers = {}, .kind = kind, .data = std::move(data), .blob = {}};
}

rust::Vec<BodyPart> toFormParts(jsi::Runtime& runtime, const jsi::Array& jsParts) {
  rust::Vec<BodyPart> parts;
  for (size_t index = 0; index < jsParts.size(runtime); index++) {
    auto jsPart = jsParts.getValueAtIndex(runtime, index).asObject(runtime);
    BodyPart part;
    if (jsPart.hasProperty(runtime, "string")) {
      part = toPart(BodyKind::Text, getString(runtime, jsPart, "string"));
    } else if (jsPart.hasProperty(runtime, "uri")) {
      part = toPart(BodyKind::File, getString(runtime, jsPart, "uri"));
    } else {
      // `FormData` doesn't pass on what's in a `Blob`.
      throw jsi::JSError(runtime, "Forms can only have text, and files with a `uri`.");
    }
    auto headers = jsPart.getProperty(runtime, "headers").asObject(runtime).asArray(runtime);
    for (size_t header = 0; header < headers.size(runtime); header++) {
      auto pair = headers.getValueAtIndex(runtime, header).asObject(runtime).asArray(runtime);
      part.headers.push_back(HttpHeader{
          .name = toRust(pair.getValueAtIndex(runtime, 0).asString(runtime).utf8(runtime)),
          .value = toRust(pair.getValueAtIndex(runtime, 1).asString(runtime).utf8(runtime))});
    }
    parts.push_back(std::move(part));
  }
  return parts;
}

// `convertRequestBody` in JavaScript makes the data.
RequestBody toBody(jsi::Runtime& runtime, const jsi::Object& data) {
  if (auto form = data.getProperty(runtime, "formData"); form.isObject()) {
    return {
        .is_form = true,
        .parts = toFormParts(runtime, form.getObject(runtime).asArray(runtime))};
  }
  BodyPart part;
  rust::String type;
  if (data.getProperty(runtime, "string").isString()) {
    part = toPart(BodyKind::Text, getString(runtime, data, "string"));
    type = "text/plain;charset=UTF-8";
  } else if (data.getProperty(runtime, "base64").isString()) {
    part = toPart(BodyKind::Base64, getString(runtime, data, "base64"));
  } else if (auto blob = data.getProperty(runtime, "blob"); blob.isObject()) {
    auto object = blob.getObject(runtime);
    part = toPart(BodyKind::Blob, {});
    part.blob = toSlice(runtime, object);
    type = getString(runtime, object, "type");
  } else if (data.getProperty(runtime, "uri").isString()) {
    part = toPart(BodyKind::File, getString(runtime, data, "uri"));
  } else {
    return {.is_form = false, .parts = {}};
  }
  if (!type.empty()) {
    part.headers.push_back(HttpHeader{.name = "content-type", .value = std::move(type)});
  }
  RequestBody body{.is_form = false, .parts = {}};
  body.parts.push_back(std::move(part));
  return body;
}

class Networking final : public react::NativeNetworkingAndroidCxxSpec<Networking> {
 public:
  Networking(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Requests>> requests,
      SharedBlobs blobs,
      std::weak_ptr<JsThread> thread)
      : NativeNetworkingAndroidCxxSpec(std::move(jsInvoker)),
        requests_(std::move(requests)),
        blobs_(std::move(blobs)),
        thread_(std::move(thread)) {}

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
    auto response = std::make_unique<ResponseEvents>(jsInvoker_, blobs_, id);
    // These change nothing, and can go on for as long as the app runs.
    if (method != "GET" && method != "HEAD") {
      response->holdApp(thread_);
    }
    (*requests_)->send(id, std::move(request), **blobs_, std::move(response));
  }

  void abortRequest(jsi::Runtime&, double requestId) {
    (*requests_)->cancel(static_cast<int32_t>(requestId));
  }

  void clearCookies(jsi::Runtime&, const react::AsyncCallback<bool>& callback) {
    callback((*requests_)->clear_cookies());
  }

  // Events are sent whether or not anything listens.
  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const rust::Box<Requests>> requests_;
  SharedBlobs blobs_;
  std::weak_ptr<JsThread> thread_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeNetworking(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Requests>> requests,
    SharedBlobs blobs,
    std::weak_ptr<JsThread> thread) {
  return std::make_shared<Networking>(
      std::move(jsInvoker), std::move(requests), std::move(blobs), std::move(thread));
}

} // namespace thinpane
