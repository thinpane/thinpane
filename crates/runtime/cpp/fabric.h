#pragma once

#include <cstdint>
#include <functional>
#include <memory>
#include <mutex>
#include <unordered_map>
#include <vector>

#include <react/renderer/componentregistry/ComponentDescriptorProviderRegistry.h>
#include <react/renderer/components/view/TouchEventEmitter.h>
#include <react/renderer/scheduler/Scheduler.h>
#include <react/renderer/scheduler/SchedulerDelegate.h>
#include <react/renderer/scheduler/SurfaceHandler.h>
#include <react/runtime/ReactInstance.h>

#include "rust/cxx.h"
#include "text_layouts.h"

namespace host {

enum class DragPhase : uint8_t;
struct Events;
struct Offset;
struct Touch;
struct Transaction;
struct WindowMetrics;

// React Native's renderer, showing one app in one window.
class Fabric final : facebook::react::SchedulerDelegate {
 public:
  Fabric(facebook::react::ReactInstance& react, std::shared_ptr<rust::Box<Events>> events);

  void start(const std::string& app, const WindowMetrics& metrics);
  void resize(const WindowMetrics& metrics);
  void takeTransaction(Transaction& transaction);
  void touch(const Touch& touch);
  void scrolled(facebook::react::Tag tag, const Offset& offset);
  void dragged(facebook::react::Tag tag, DragPhase phase, const Offset& offset);

  // Unmounts the app. Has to be called before the JavaScript thread stops.
  void stop();

 private:
  void takeMutations(Transaction& transaction);
  void setText(Transaction& transaction, const facebook::react::ShadowView& view) const;

  void schedulerShouldRenderTransactions(
      const std::shared_ptr<const facebook::react::MountingCoordinator>& coordinator) override;

  void schedulerDidDispatchCommand(
      const facebook::react::ShadowView& view,
      const std::string& name,
      const folly::dynamic& arguments) override;

  // The app's tree is taken when it should be shown, not on every commit.
  void schedulerDidFinishTransaction(
      const std::shared_ptr<const facebook::react::MountingCoordinator>&) override {}

  // These belong to features that are off, or that no component uses yet.
  void schedulerShouldMergeReactRevision(facebook::react::SurfaceId) override {}
  void schedulerDidRequestPreliminaryViewAllocation(const facebook::react::ShadowNode&) override {}
  void schedulerDidSendAccessibilityEvent(
      const facebook::react::ShadowView&, const std::string&) override {}
  void schedulerDidSetIsJSResponder(const facebook::react::ShadowView&, bool, bool) override {}
  void schedulerShouldSynchronouslyUpdateViewOnUIThread(
      facebook::react::Tag, const folly::dynamic&) override {}
  void schedulerDidUpdateShadowTree(
      const std::unordered_map<facebook::react::Tag, folly::dynamic>&) override {}
  void schedulerDidCaptureViewSnapshot(
      facebook::react::Tag, facebook::react::SurfaceId) override {}
  void schedulerDidSetViewSnapshot(
      facebook::react::Tag, facebook::react::Tag, facebook::react::SurfaceId) override {}
  void schedulerDidClearPendingSnapshots() override {}

  std::shared_ptr<rust::Box<Events>> events_;
  // The scheduler keeps a reference to the components. They aren't shared between
  // runtimes, because React Native doesn't lock them when starting one.
  std::unique_ptr<const facebook::react::ComponentDescriptorProviderRegistry> components_;
  std::shared_ptr<const TextLayouts> textLayouts_;
  facebook::react::Scheduler scheduler_;
  std::unique_ptr<facebook::react::SurfaceHandler> surface_;

  // Sends events to each mounted view.
  std::unordered_map<facebook::react::Tag, facebook::react::SharedTouchEventEmitter> emitters_;
  std::unordered_map<facebook::react::Tag, facebook::react::ShadowView> scrollViews_;

  // What JavaScript told views to do since the last transaction.
  std::mutex commandsMutex_;
  std::vector<std::function<void(Transaction&)>> commands_;
  // The touched view's. Kept until the touch ends even if the view goes, because
  // JavaScript has to see the end of every touch.
  facebook::react::SharedTouchEventEmitter touched_;
};

} // namespace host
