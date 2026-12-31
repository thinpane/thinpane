#pragma once

#include <atomic>
#include <functional>

#include <react/renderer/animationbackend/AnimationChoreographer.h>

namespace thinpane {

// Runs React Native's animations when a frame is drawn, on the thread that draws.
class Choreographer final : public facebook::react::AnimationChoreographer {
 public:
  // `request` asks for a frame, on any thread.
  explicit Choreographer(std::function<void()> request) : request_(std::move(request)) {}

  void resume() override {
    running_ = true;
    request_();
  }

  void pause() override {
    running_ = false;
  }

  void run() const {
    if (!running_) {
      return;
    }
    onAnimationFrame(now());
    // Unless that was the end of the last one.
    if (running_) {
      request_();
    }
  }

 private:
  std::function<void()> request_;
  std::atomic<bool> running_{false};
};

} // namespace thinpane
