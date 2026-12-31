#pragma once

#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <cstdint>
#include <deque>
#include <functional>
#include <memory>
#include <mutex>
#include <optional>
#include <thread>
#include <unordered_map>

#include <cxxreact/MessageQueueThread.h>
#include <react/runtime/PlatformTimerRegistry.h>

namespace thinpane {

// The thread JavaScript runs on. It also waits for JavaScript's timers, so that
// neither needs a thread of its own.
class JsThread final : public facebook::react::MessageQueueThread {
 public:
  JsThread();
  ~JsThread() override;

  void runOnQueue(std::function<void()>&& task) override;
  void runOnQueueSync(std::function<void()>&& task) override;
  void quitSynchronous() override;

  using Clock = std::chrono::steady_clock;

  void startTimer(uint32_t id, Clock::duration delay, bool repeat, std::function<void()> fire);
  void stopTimer(uint32_t id);

  // Calls it once, on the thread, when there's no `Work` and nothing is left to do until a
  // timer is due or something new comes in.
  void whenIdle(std::function<void()> callback);

 private:
  friend class Work;

  struct Timer {
    Clock::time_point due;
    std::optional<Clock::duration> interval;
    std::function<void()> fire;
  };

  void run();
  std::function<void()> takeNext(std::unique_lock<std::mutex>& lock);

  std::mutex mutex_;
  std::condition_variable wake_;
  std::deque<std::function<void()>> tasks_;
  std::unordered_map<uint32_t, Timer> timers_;
  std::function<void()> idleCallback_;
  size_t works_{0};
  bool quitting_{false};
  std::thread thread_;
};

// Something that's done elsewhere, whose result JavaScript waits for. It ends with this,
// which can be on any thread, once the result is in the queue.
class Work {
 public:
  explicit Work(std::weak_ptr<JsThread> thread);
  ~Work();
  Work(const Work&) = delete;
  Work& operator=(const Work&) = delete;

 private:
  std::weak_ptr<JsThread> thread_;
};

// Connects React Native's TimerManager to the thread's timers.
class Timers final : public facebook::react::PlatformTimerRegistry {
 public:
  explicit Timers(std::shared_ptr<JsThread> thread) : thread_(std::move(thread)) {}

  void createTimer(uint32_t id, double delayMs) override;
  void createRecurringTimer(uint32_t id, double delayMs) override;
  void deleteTimer(uint32_t id) override;
  void setTimerManager(std::weak_ptr<facebook::react::TimerManager> manager) override;

 private:
  void start(uint32_t id, double delayMs, bool repeat);

  std::shared_ptr<JsThread> thread_;
  std::weak_ptr<facebook::react::TimerManager> manager_;
};

} // namespace thinpane
