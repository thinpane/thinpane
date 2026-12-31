#pragma once

#include <functional>
#include <memory>
#include <string>
#include <utility>

#include <ReactCommon/CallInvoker.h>
#include <react/bridging/Bridging.h>

#include "promises.h"

namespace thinpane {

// Settles a promise of JavaScript's from any thread.
template <typename Value>
class Settler {
 public:
  using Promise = facebook::react::AsyncPromise<Value>;

  Settler(std::shared_ptr<facebook::react::CallInvoker> jsInvoker, Promise promise)
      : jsInvoker_(std::move(jsInvoker)), promise_(std::move(promise)) {}

  void resolve(Value value) {
    // Some values can't be copied, which functions have to be.
    settle([value = std::make_shared<Value>(std::move(value))](Promise& promise) {
      promise.resolve(std::move(*value));
    });
  }

  void reject(rust::Str reason) {
    settle([reason = std::string(reason)](Promise& promise) {
      promise.reject(facebook::react::Error(reason));
    });
  }

 private:
  // The promise has to be let go of on JavaScript's thread.
  void settle(std::function<void(Promise&)> how) {
    jsInvoker_->invokeAsync(
        [how = std::move(how), promise = std::move(promise_)]() mutable { how(promise); });
  }

  std::shared_ptr<facebook::react::CallInvoker> jsInvoker_;
  Promise promise_;
};

class BooleanSettler final : public BooleanPromise {
 public:
  explicit BooleanSettler(Settler<bool> settler) : settler_(std::move(settler)) {}

  void resolve(bool value) override {
    settler_.resolve(value);
  }

  void reject(rust::Str reason) override {
    settler_.reject(reason);
  }

 private:
  Settler<bool> settler_;
};

class TextSettler final : public TextPromise {
 public:
  explicit TextSettler(Settler<std::string> settler) : settler_(std::move(settler)) {}

  void resolve(rust::Str text) override {
    settler_.resolve(std::string(text));
  }

  void reject(rust::Str reason) override {
    settler_.reject(reason);
  }

 private:
  Settler<std::string> settler_;
};

} // namespace thinpane
