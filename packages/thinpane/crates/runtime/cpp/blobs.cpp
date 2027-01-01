#include "blobs.h"

#include <utility>
#include <vector>

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/ArrayBuffer.h>
#include <react/bridging/Bridging.h>

#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "settler.h"
#include "web_sockets.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

// All JavaScript blobs with the same data share one of these. The data goes when
// it's garbage collected, which can happen on any thread.
class BlobCollector final : public jsi::HostObject {
 public:
  BlobCollector(SharedBlobs blobs, rust::String id)
      : blobs_(std::move(blobs)), id_(std::move(id)) {}
  ~BlobCollector() override {
    (*blobs_)->remove(id_);
  }

 private:
  SharedBlobs blobs_;
  rust::String id_;
};

jsi::Object makeCollector(jsi::Runtime& runtime, const SharedBlobs& blobs, rust::String id) {
  auto memory = (*blobs)->memory(id);
  auto collector = jsi::Object::createFromHostObject(
      runtime, std::make_shared<BlobCollector>(blobs, std::move(id)));
  // Otherwise the engine doesn't know that there's much to gain from collecting it.
  collector.setExternalMemoryPressure(runtime, memory);
  return collector;
}

class BlobModule final : public react::NativeBlobModuleCxxSpec<BlobModule> {
 public:
  BlobModule(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      SharedBlobs blobs,
      std::shared_ptr<const WebSockets> webSockets)
      : NativeBlobModuleCxxSpec(std::move(jsInvoker)),
        blobs_(std::move(blobs)),
        webSockets_(std::move(webSockets)) {}

  // `URL.createObjectURL` makes addresses with it.
  jsi::Object getConstants(jsi::Runtime& runtime) {
    jsi::Object constants(runtime);
    constants.setProperty(runtime, "BLOB_URI_SCHEME", "blob");
    return constants;
  }

  void createFromParts(jsi::Runtime& runtime, jsi::Array parts, const std::string& id) {
    rust::Vec<BlobPart> toJoin;
    for (size_t index = 0; index < parts.size(runtime); index++) {
      auto part = parts.getValueAtIndex(runtime, index).asObject(runtime);
      auto data = part.getProperty(runtime, "data");
      if (data.isString()) {
        toJoin.push_back(BlobPart{
            .is_text = true, .text = getString(runtime, part, "data"), .blob = {}});
      } else {
        toJoin.push_back(BlobPart{
            .is_text = false,
            .text = {},
            .blob = toSlice(runtime, data.asObject(runtime))});
      }
    }
    try {
      (*blobs_)->join(toRust(id), std::move(toJoin));
    } catch (const rust::Error& error) {
      throw jsi::JSError(runtime, error.what());
    }
  }

  void release(jsi::Runtime&, const std::string& id) {
    (*blobs_)->remove(toRust(id));
  }

  // Requests can always be answered with blobs.
  void addNetworkingHandler(jsi::Runtime&) {}

  // From here on, this WebSocket gets binary messages as blobs.
  void addWebSocketHandler(jsi::Runtime&, double id) {
    webSockets_->withBlobs->insert(static_cast<int32_t>(id));
  }

  void removeWebSocketHandler(jsi::Runtime&, double id) {
    webSockets_->withBlobs->erase(static_cast<int32_t>(id));
  }

  void sendOverSocket(jsi::Runtime& runtime, jsi::Object blob, double id) {
    try {
      webSockets_->sockets->send_blob(
          static_cast<int32_t>(id), **blobs_, toSlice(runtime, blob));
    } catch (const rust::Error& error) {
      throw jsi::JSError(runtime, error.what());
    }
  }

 private:
  SharedBlobs blobs_;
  std::shared_ptr<const WebSockets> webSockets_;
};

// What JavaScript has as an `ArrayBuffer`.
class Bytes final : public jsi::MutableBuffer {
 public:
  explicit Bytes(rust::Vec<uint8_t> bytes) : bytes_(std::move(bytes)) {}

  size_t size() const override {
    return bytes_.size();
  }

  uint8_t* data() override {
    return bytes_.data();
  }

 private:
  rust::Vec<uint8_t> bytes_;
};

class BytesSettler final : public BytesPromise {
 public:
  explicit BytesSettler(Settler<react::AsyncArrayBuffer> settler)
      : settler_(std::move(settler)) {}

  void resolve(rust::Vec<uint8_t> bytes) override {
    settler_.resolve(react::AsyncArrayBuffer::wrap(std::make_shared<Bytes>(std::move(bytes))));
  }

  void reject(rust::Str reason) override {
    settler_.reject(reason);
  }

 private:
  Settler<react::AsyncArrayBuffer> settler_;
};

class FileReader final : public react::NativeFileReaderModuleCxxSpec<FileReader> {
 public:
  using Promise = react::AsyncPromise<std::string>;

  FileReader(std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs)
      : NativeFileReaderModuleCxxSpec(std::move(jsInvoker)), blobs_(std::move(blobs)) {
    // It's not in React Native's spec yet.
    methodMap_["readAsArrayBuffer"] = MethodMetadata{
        .argCount = 1,
        .invoker = [](jsi::Runtime& runtime,
                      TurboModule& module,
                      const jsi::Value* args,
                      size_t count) -> jsi::Value {
          if (count == 0) {
            throw jsi::JSError(runtime, "A blob is missing.");
          }
          auto& reader = static_cast<FileReader&>(module);
          return react::bridging::callFromJs<jsi::Value>(
              runtime,
              &FileReader::readAsArrayBuffer,
              reader.jsInvoker_,
              &reader,
              args[0].asObject(runtime));
        }};
  }

  react::AsyncPromise<react::AsyncArrayBuffer> readAsArrayBuffer(
      jsi::Runtime& runtime, jsi::Object blob) {
    react::AsyncPromise<react::AsyncArrayBuffer> promise(runtime, jsInvoker_);
    (*blobs_)->read_bytes(
        toSlice(runtime, blob),
        std::make_unique<BytesSettler>(Settler<react::AsyncArrayBuffer>(jsInvoker_, promise)));
    return promise;
  }

  Promise readAsText(jsi::Runtime& runtime, jsi::Object blob, const std::string& encoding) {
    Promise promise(runtime, jsInvoker_);
    (*blobs_)->read_text(toSlice(runtime, blob), toRust(encoding), makeSettler(promise));
    return promise;
  }

  Promise readAsDataURL(jsi::Runtime& runtime, jsi::Object blob) {
    Promise promise(runtime, jsInvoker_);
    (*blobs_)->read_data_url(
        toSlice(runtime, blob), getString(runtime, blob, "type"), makeSettler(promise));
    return promise;
  }

 private:
  std::unique_ptr<TextPromise> makeSettler(Promise promise) {
    return std::make_unique<TextSettler>(
        Settler<std::string>(jsInvoker_, std::move(promise)));
  }

  SharedBlobs blobs_;
};

} // namespace

BlobSlice toSlice(jsi::Runtime& runtime, const jsi::Object& blob) {
  return {
      .id = getString(runtime, blob, "blobId"),
      .offset = blob.getProperty(runtime, "offset").asNumber(),
      .size = blob.getProperty(runtime, "size").asNumber(),
  };
}

jsi::Object storeBlob(
    jsi::Runtime& runtime,
    const SharedBlobs& blobs,
    rust::Vec<uint8_t> data,
    const rust::String& type) {
  auto size = static_cast<double>(data.size());
  auto id = (*blobs)->add(std::move(data));
  jsi::Object blob(runtime);
  blob.setProperty(runtime, "blobId", toJs(runtime, id));
  blob.setProperty(runtime, "offset", 0);
  blob.setProperty(runtime, "size", size);
  blob.setProperty(runtime, "type", toJs(runtime, type));
  blob.setProperty(runtime, "__collector", makeCollector(runtime, blobs, std::move(id)));
  return blob;
}

FileMaker makeFiles(const SharedBlobs& blobs, const rust::Vec<FileBlob>& files) {
  std::vector<std::pair<FileBlob, std::shared_ptr<BlobCollector>>> collected;
  for (const auto& file : files) {
    collected.emplace_back(file, std::make_shared<BlobCollector>(blobs, file.blob_id));
  }
  return [collected = std::move(collected)](jsi::Runtime& runtime) {
    jsi::Array array(runtime, collected.size());
    for (size_t index = 0; index < collected.size(); index++) {
      const auto& [file, collector] = collected[index];
      jsi::Object data(runtime);
      data.setProperty(runtime, "blobId", toJs(runtime, file.blob_id));
      data.setProperty(runtime, "offset", 0);
      data.setProperty(runtime, "size", file.size);
      data.setProperty(runtime, "type", toJs(runtime, file.kind));
      data.setProperty(runtime, "name", toJs(runtime, file.name));
      data.setProperty(runtime, "lastModified", file.last_modified);
      data.setProperty(
          runtime, "__collector", jsi::Object::createFromHostObject(runtime, collector));
      // Its constructor only takes other blobs. React Native goes around it in the same way.
      auto prototype = runtime.global()
                           .getPropertyAsObject(runtime, "File")
                           .getProperty(runtime, "prototype");
      auto made = jsi::Object::create(runtime, prototype);
      made.setProperty(runtime, "data", std::move(data));
      if (!file.uri.empty()) {
        // `FormData` sends it from there.
        made.setProperty(runtime, "uri", toJs(runtime, file.uri));
        made.setProperty(runtime, "path", toJs(runtime, file.path));
      }
      array.setValueAtIndex(runtime, index, std::move(made));
    }
    return array;
  };
}

std::shared_ptr<react::TurboModule> makeBlobModule(
    jsi::Runtime& runtime,
    std::shared_ptr<react::CallInvoker> jsInvoker,
    SharedBlobs blobs,
    std::shared_ptr<const WebSockets> webSockets) {
  // `BlobManager` calls this for each blob it makes.
  constexpr const char* name = "__blobCollectorProvider";
  runtime.global().setProperty(
      runtime,
      name,
      jsi::Function::createFromHostFunction(
          runtime,
          jsi::PropNameID::forAscii(runtime, name),
          1,
          [blobs](jsi::Runtime& runtime, const jsi::Value&, const jsi::Value* args, size_t count)
              -> jsi::Value {
            if (count == 0) {
              throw jsi::JSError(runtime, "A blob's id is missing.");
            }
            return makeCollector(
                runtime, blobs, toRust(args[0].asString(runtime).utf8(runtime)));
          }));
  return std::make_shared<BlobModule>(
      std::move(jsInvoker), std::move(blobs), std::move(webSockets));
}

std::shared_ptr<react::TurboModule> makeFileReader(
    std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs) {
  return std::make_shared<FileReader>(std::move(jsInvoker), std::move(blobs));
}

} // namespace thinpane
