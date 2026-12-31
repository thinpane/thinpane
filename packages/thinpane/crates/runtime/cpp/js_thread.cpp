#include "js_thread.h"

#include <algorithm>
#include <future>
#include <utility>

#include <react/runtime/TimerManager.h>

namespace thinpane {

JsThread::JsThread() : thread_([this] { run(); }) {}

JsThread::~JsThread() {
  quitSynchronous();
}

void JsThread::runOnQueue(std::function<void()>&& task) {
  {
    std::lock_guard lock(mutex_);
    if (quitting_) {
      return;
    }
    tasks_.push_back(std::move(task));
  }
  wake_.notify_one();
}

void JsThread::runOnQueueSync(std::function<void()>&& task) {
  if (std::this_thread::get_id() == thread_.get_id()) {
    task();
    return;
  }

  // If the thread quits first, the task is destroyed without running, and the
  // broken promise ends the wait.
  auto done = std::make_shared<std::promise<void>>();
  auto finished = done->get_future();
  runOnQueue([task = std::move(task), done = std::move(done)] {
    task();
    done->set_value();
  });
  finished.wait();
}

void JsThread::quitSynchronous() {
  {
    std::lock_guard lock(mutex_);
    quitting_ = true;
  }
  wake_.notify_one();
  if (thread_.joinable()) {
    thread_.join();
  }
}

void JsThread::startTimer(uint32_t id, Clock::duration delay, bool repeat, std::function<void()> fire) {
  {
    std::lock_guard lock(mutex_);
    timers_[id] = Timer{
        .due = Clock::now() + delay,
        .interval = repeat ? std::optional(delay) : std::nullopt,
        .fire = std::move(fire),
    };
  }
  wake_.notify_one();
}

void JsThread::stopTimer(uint32_t id) {
  std::lock_guard lock(mutex_);
  timers_.erase(id);
}

void JsThread::whenIdle(std::function<void()> callback) {
  {
    std::lock_guard lock(mutex_);
    idleCallback_ = std::move(callback);
  }
  wake_.notify_one();
}

void JsThread::run() {
  std::unique_lock lock(mutex_);
  while (auto task = takeNext(lock)) {
    lock.unlock();
    task();
    task = nullptr;
    lock.lock();
  }

  // Dropping what's left can run arbitrary destructors, so don't hold the lock.
  auto tasks = std::exchange(tasks_, {});
  auto timers = std::exchange(timers_, {});
  lock.unlock();
}

// Waits for a due timer or a task. Returns an empty function when quitting.
std::function<void()> JsThread::takeNext(std::unique_lock<std::mutex>& lock) {
  while (!quitting_) {
    auto next = std::ranges::min_element(
        timers_, {}, [](const auto& entry) { return std::pair(entry.second.due, entry.first); });
    auto now = Clock::now();

    if (next != timers_.end() && next->second.due <= now) {
      auto& timer = next->second;
      if (timer.interval) {
        timer.due = now + *timer.interval;
        return timer.fire;
      }
      auto fire = std::move(timer.fire);
      timers_.erase(next);
      return fire;
    }

    if (!tasks_.empty()) {
      auto task = std::move(tasks_.front());
      tasks_.pop_front();
      return task;
    }

    if (idleCallback_ && works_ == 0) {
      return std::exchange(idleCallback_, {});
    }

    if (next != timers_.end()) {
      wake_.wait_until(lock, next->second.due);
    } else {
      wake_.wait(lock);
    }
  }
  return {};
}

Work::Work(std::weak_ptr<JsThread> thread) : thread_(std::move(thread)) {
  if (auto strong = thread_.lock()) {
    std::lock_guard lock(strong->mutex_);
    strong->works_++;
  }
}

Work::~Work() {
  if (auto strong = thread_.lock()) {
    {
      std::lock_guard lock(strong->mutex_);
      strong->works_--;
    }
    strong->wake_.notify_one();
  }
}

void Timers::createTimer(uint32_t id, double delayMs) {
  start(id, delayMs, false);
}

void Timers::createRecurringTimer(uint32_t id, double delayMs) {
  start(id, delayMs, true);
}

void Timers::deleteTimer(uint32_t id) {
  thread_->stopTimer(id);
}

void Timers::setTimerManager(std::weak_ptr<facebook::react::TimerManager> manager) {
  manager_ = std::move(manager);
}

void Timers::start(uint32_t id, double delayMs, bool repeat) {
  // Browsers cap delays at the largest 32-bit integer. It also keeps the
  // conversion below in range. A repeating timer needs a non-zero interval, or
  // it would never let tasks run.
  auto delay = std::chrono::duration<double, std::milli>(
      std::clamp(delayMs, repeat ? 1.0 : 0.0, 2147483647.0));
  thread_->startTimer(
      id, std::chrono::duration_cast<JsThread::Clock::duration>(delay), repeat, [id, manager = manager_] {
        if (auto strong = manager.lock()) {
          strong->callTimer(static_cast<facebook::react::TimerHandle>(id));
        }
      });
}

} // namespace thinpane
