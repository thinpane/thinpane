#include "blobs.h"

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/Bridging.h>

#include "js_strings.h"
#include "runtime/src/lib.rs.h"

namespace host {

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
  auto size = (*blobs)->size(id);
  auto collector = jsi::Object::createFromHostObject(
      runtime, std::make_shared<BlobCollector>(blobs, std::move(id)));
  // Otherwise the engine doesn't know that there's much to gain from collecting it.
  collector.setExternalMemoryPressure(runtime, size);
  return collector;
}

rust::String getString(jsi::Runtime& runtime, const jsi::Object& object, const char* name) {
  auto value = object.getProperty(runtime, name);
  return value.isString() ? toRust(value.getString(runtime).utf8(runtime)) : rust::String();
}

BlobSlice toSlice(jsi::Runtime& runtime, const jsi::Object& blob) {
  return {
      .id = getString(runtime, blob, "blobId"),
      .offset = blob.getProperty(runtime, "offset").asNumber(),
      .size = blob.getProperty(runtime, "size").asNumber(),
  };
}

class BlobModule final : public react::NativeBlobModuleCxxSpec<BlobModule> {
 public:
  BlobModule(std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs)
      : NativeBlobModuleCxxSpec(std::move(jsInvoker)), blobs_(std::move(blobs)) {}

  // Without a scheme, `URL.createObjectURL` says that it doesn't work.
  jsi::Object getConstants(jsi::Runtime& runtime) {
    return jsi::Object(runtime);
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

  void addWebSocketHandler(jsi::Runtime& runtime, double) {
    refuseWebSockets(runtime);
  }

  void removeWebSocketHandler(jsi::Runtime& runtime, double) {
    refuseWebSockets(runtime);
  }

  void sendOverSocket(jsi::Runtime& runtime, jsi::Object, double) {
    refuseWebSockets(runtime);
  }

 private:
  [[noreturn]] static void refuseWebSockets(jsi::Runtime& runtime) {
    throw jsi::JSError(runtime, "WebSockets aren't supported yet.");
  }

  SharedBlobs blobs_;
};

class FileReader final : public react::NativeFileReaderModuleCxxSpec<FileReader> {
 public:
  using Promise = react::AsyncPromise<std::string>;

  FileReader(std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs)
      : NativeFileReaderModuleCxxSpec(std::move(jsInvoker)), blobs_(std::move(blobs)) {}

  Promise readAsText(jsi::Runtime& runtime, jsi::Object blob, const std::string& encoding) {
    return settle(runtime, [&] {
      return (*blobs_)->read_text(toSlice(runtime, blob), toRust(encoding));
    });
  }

  Promise readAsDataURL(jsi::Runtime& runtime, jsi::Object blob) {
    return settle(runtime, [&] {
      return (*blobs_)->read_data_url(
          toSlice(runtime, blob), getString(runtime, blob, "type"));
    });
  }

 private:
  template <typename Read>
  Promise settle(jsi::Runtime& runtime, Read read) {
    Promise promise(runtime, jsInvoker_);
    try {
      promise.resolve(std::string(read()));
    } catch (const rust::Error& error) {
      promise.reject(react::Error(error.what()));
    }
    return promise;
  }

  SharedBlobs blobs_;
};

} // namespace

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

std::shared_ptr<react::TurboModule> makeBlobModule(
    jsi::Runtime& runtime, std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs) {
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
  return std::make_shared<BlobModule>(std::move(jsInvoker), std::move(blobs));
}

std::shared_ptr<react::TurboModule> makeFileReader(
    std::shared_ptr<react::CallInvoker> jsInvoker, SharedBlobs blobs) {
  return std::make_shared<FileReader>(std::move(jsInvoker), std::move(blobs));
}

} // namespace host
