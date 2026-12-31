#pragma once

#include <mutex>
#include <optional>
#include <unordered_map>
#include <vector>

#include <react/renderer/mounting/ShadowTree.h>
#include <react/renderer/uimanager/UIManagerCommitHook.h>
#include <react/utils/Telemetry.h>

namespace thinpane {

// Remembers which commits contain the latest animated values. React Native adds
// them to those by React, but not to those that only change state, like how far
// something is scrolled.
class AnimatedCommits final : public facebook::react::UIManagerCommitHook {
 public:
  using TimePoint = facebook::react::TelemetryTimePoint;

  // When the last of a surface's that ended by `end` started, if there's any. `end`
  // can't go back.
  std::optional<TimePoint> startOfLast(facebook::react::SurfaceId surface, TimePoint end) {
    std::lock_guard lock(mutex_);
    auto& [commits, last] = surfaces_[surface];
    std::erase_if(commits, [&](const Commit& commit) {
      if (commit.end > end) {
        return false;
      }
      last = commit.start;
      return true;
    });
    return last;
  }

  void forget(facebook::react::SurfaceId surface) {
    std::lock_guard lock(mutex_);
    surfaces_.erase(surface);
  }

  void commitHookWasRegistered(const facebook::react::UIManager&) noexcept override {}
  void commitHookWasUnregistered(const facebook::react::UIManager&) noexcept override {}

  facebook::react::RootShadowNode::Unshared shadowTreeWillCommit(
      const facebook::react::ShadowTree&,
      const facebook::react::RootShadowNode::Shared&,
      const facebook::react::RootShadowNode::Unshared& root,
      const facebook::react::ShadowTreeCommitOptions& options) noexcept override {
    using Source = facebook::react::ShadowTreeCommitSource;
    containsValues_ = options.source == Source::React ||
        options.source == Source::AnimationEndSync || options.source == Source::ReactRevisionMerge;
    return root;
  }

  // Called on the same thread, unless the commit failed and is tried again.
  void shadowTreeDidCommit(
      const facebook::react::ShadowTree& tree,
      const facebook::react::RootShadowNode::Shared& root,
      const std::vector<const facebook::react::LayoutableShadowNode*>&) noexcept override {
    if (!containsValues_) {
      return;
    }
    const auto revision = tree.getCurrentRevision();
    // Otherwise there already is another one. The values are then kept until the
    // next, which does no harm.
    if (revision.rootShadowNode == root) {
      std::lock_guard lock(mutex_);
      surfaces_[tree.getSurfaceId()].commits.push_back(
          {.start = revision.telemetry.getCommitStartTime(),
           .end = revision.telemetry.getCommitEndTime()});
    }
  }

 private:
  struct Commit {
    TimePoint start;
    TimePoint end;
  };

  struct Surface {
    // Those not asked about yet, in order.
    std::vector<Commit> commits;
    std::optional<TimePoint> last;
  };

  static inline thread_local bool containsValues_ = false;

  std::mutex mutex_;
  std::unordered_map<facebook::react::SurfaceId, Surface> surfaces_;
};

} // namespace thinpane
