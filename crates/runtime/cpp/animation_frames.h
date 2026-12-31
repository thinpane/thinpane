#pragma once

#include <atomic>
#include <functional>
#include <map>
#include <memory>

#include <ReactCommon/RuntimeExecutor.h>
#include <jsi/jsi.h>

namespace thinpane {

// Functions JavaScript wants called when the next frame starts. React Native's
// own `requestAnimationFrame` is a timer that doesn't wait, and expects the
// platform's timers to follow the screen.
//
// Everything is used on the JavaScript thread, except `start`.
class AnimationFrames final : public std::enable_shared_from_this<AnimationFrames> {
 public:
  // `request` asks for a frame, which `start` announces.
  AnimationFrames(facebook::react::RuntimeExecutor executor, std::function<void()> request)
      : executor_(std::move(executor)), request_(std::move(request)) {}

  void install(facebook::jsi::Runtime& runtime);

  void start();

  // Functions can't outlive the runtime.
  void stop();

 private:
  int add(facebook::jsi::Function callback);

  facebook::react::RuntimeExecutor executor_;
  std::function<void()> request_;
  std::atomic<bool> requested_{false};
  // By identifier, which grows, so they're in the order they were added.
  std::map<int, facebook::jsi::Function> callbacks_;
  int lastId_{0};
  bool stopped_{false};
};

} // namespace thinpane
