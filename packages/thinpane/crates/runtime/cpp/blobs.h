#pragma once

#include <cstdint>
#include <functional>
#include <memory>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>
#include <jsi/jsi.h>

#include "rust/cxx.h"

namespace thinpane {

struct BlobSlice;
struct Blobs;
struct FileBlob;
struct WebSockets;

using SharedBlobs = std::shared_ptr<const rust::Box<Blobs>>;

// Which bytes a JavaScript blob's data stands for.
BlobSlice toSlice(facebook::jsi::Runtime& runtime, const facebook::jsi::Object& blob);

// Stores data, and returns what JavaScript makes a `Blob` from. The data goes when
// JavaScript has let go of that.
facebook::jsi::Object storeBlob(
    facebook::jsi::Runtime& runtime,
    const SharedBlobs& blobs,
    rust::Vec<uint8_t> data,
    const rust::String& type);

// Makes an array of `File`s.
using FileMaker = std::function<facebook::jsi::Array(facebook::jsi::Runtime& runtime)>;

// The data of the files goes when JavaScript has let go of them, or with the function if
// that's never called.
FileMaker makeFiles(const SharedBlobs& blobs, const rust::Vec<FileBlob>& files);

// The native module behind `Blob`.
std::shared_ptr<facebook::react::TurboModule> makeBlobModule(
    facebook::jsi::Runtime& runtime,
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    SharedBlobs blobs,
    std::shared_ptr<const WebSockets> webSockets);

// The native module behind `FileReader`.
std::shared_ptr<facebook::react::TurboModule> makeFileReader(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker, SharedBlobs blobs);

} // namespace thinpane
