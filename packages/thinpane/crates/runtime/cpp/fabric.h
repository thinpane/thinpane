#pragma once

#include <atomic>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

#include <react/renderer/componentregistry/ComponentDescriptorProviderRegistry.h>
#include <react/renderer/components/view/TouchEventEmitter.h>
#include <react/renderer/scheduler/Scheduler.h>
#include <react/renderer/scheduler/SchedulerDelegate.h>
#include <react/renderer/scheduler/SurfaceHandler.h>
#include <react/renderer/uimanager/LayoutAnimationStatusDelegate.h>
#include <react/runtime/ReactInstance.h>
#include <react/utils/Telemetry.h>

#include "animated_commits.h"
#include "blobs.h"
#include "choreographer.h"
#include "modal.h"
#include "rust/cxx.h"
#include "text_layouts.h"

namespace facebook::react {
class LayoutAnimationDriver;
}

namespace thinpane {

enum class ScrollPhase : uint8_t;
class Elements;
struct AppComponents;
struct DragEvent;
struct Events;
struct KeyPress;
struct PointerEvent;
struct Offset;
struct SelectedRows;
struct TextContext;
struct Touch;
struct Paste;
struct TextInputEvent;
struct Transaction;
struct WindowMetrics;

// React Native's renderer, showing one app in its windows. Each is known by the tag of its
// root view, which is also its surface.
class Fabric final : facebook::react::SchedulerDelegate,
                     facebook::react::LayoutAnimationStatusDelegate {
 public:
  Fabric(
      facebook::react::ReactInstance& react,
      std::shared_ptr<rust::Box<Events>> events,
      rust::Box<TextContext> textContext,
      std::shared_ptr<const rust::Box<AppComponents>> appComponents);

  // Whether React Native has a component here, by its name in JavaScript.
  static bool hasComponent(const std::string& name);

  void start(const std::string& app, const WindowMetrics& metrics);
  // Starts what shows errors, in front of the app. It outlives an app that breaks.
  void startErrors(const WindowMetrics& metrics);
  // Starts what shows another window, with nothing in it. JavaScript renders into it.
  void open(facebook::react::SurfaceId window, const WindowMetrics& metrics);
  void close(facebook::react::SurfaceId window);
  void resize(facebook::react::SurfaceId window, const WindowMetrics& metrics);
  // Has to be called when the system's colors changed.
  void recolor();
  void takeTransaction(facebook::react::SurfaceId window, Transaction& transaction);
  // The tags of the views that the last transaction left, and of some that aren't mounted.
  rust::Vec<int32_t> readingOrder(facebook::react::SurfaceId window) const;
  void touch(const Touch& touch);
  void pointer(const PointerEvent& pointer);
  // The view that wants fingers for itself, or zero.
  facebook::react::Tag scrollBlocker() const;
  void focusChanged(facebook::react::Tag tag, bool isFocused);
  // Ask a `SelectionArea` with a list for what's selected, and where rows are.
  void copyRows(facebook::react::Tag list, const SelectedRows& rows, bool isShared);
  void rowsUnmounted(facebook::react::Tag list, rust::Slice<const rust::String> ids);
  void press(facebook::react::Tag tag);
  // Tells a modal that the user wants to close it.
  void requestClose(facebook::react::Tag tag);
  // For assistive tools. It can also be a link in a text.
  void activate(facebook::react::Tag tag);
  void accessibilityAction(facebook::react::Tag tag, const std::string& name);
  void key(facebook::react::Tag tag, const KeyPress& key);
  // For events that aren't for a view: what's around the whole app, if it's there.
  facebook::react::SharedEventTarget rootTarget() const;
  void textInput(facebook::react::Tag tag, const TextInputEvent& event);
  void pasted(facebook::react::Tag tag, const Paste& paste);
  void drag(const DragEvent& event, const SharedBlobs& blobs);
  void scrolled(facebook::react::Tag tag, const Offset& offset);
  void runAnimations();
  void imageLoading(facebook::react::Tag tag);
  // The size is the file's, in pixels.
  void imageProgressed(facebook::react::Tag tag, uint64_t loaded, uint64_t total);
  void imageLoaded(
      facebook::react::Tag tag, const std::string& uri, uint32_t width, uint32_t height);
  void imageFailed(facebook::react::Tag tag, const std::string& reason, uint16_t status);
  void scrollPhaseChanged(facebook::react::Tag tag, ScrollPhase phase, const Offset& offset);
  void scrollLetGo(
      facebook::react::Tag tag,
      const Offset& offset,
      const Offset& velocity,
      const Offset& target);

  // The app's own components that JavaScript has rendered. Can't be used after this is gone.
  std::unique_ptr<Elements> elements() const;

  // Tells a `RefreshControl` how far it's pulled down.
  void pulled(facebook::react::Tag tag, float distance, bool isOver);

  // Unmounts the app. Has to be called before the JavaScript thread stops.
  void stop();

 private:
  // Null before the window has any views.
  facebook::react::SharedTouchEventEmitter outermostEmitter(
      facebook::react::SurfaceId window) const;

  void startSurface(
      const std::string& name, facebook::react::SurfaceId id, const WindowMetrics& metrics);
  void takeMutations(
      Transaction& transaction, const facebook::react::SurfaceHandler& surface);
  // Tells the main thread to do something with the next transaction for a view's window.
  void addCommand(
      const facebook::react::ShadowView& view, std::function<void(Transaction&)> command);
  void mount(const facebook::react::ShadowView& view);
  void setProps(facebook::react::Tag tag, const folly::dynamic& props);
  const facebook::react::ShadowView* findImage(facebook::react::Tag tag) const;
  void setContent(Transaction& transaction, const facebook::react::ShadowView& view) const;
  // Only does something for components the app has of its own.
  void setElement(Transaction& transaction, const facebook::react::ShadowView& view) const;
  void setText(Transaction& transaction, const facebook::react::ShadowView& view) const;
  TextLayouts::Layout getTextLayout(const facebook::react::ShadowView& view) const;
  // The view itself, or what's inside its text.
  const facebook::react::ShadowView& findTouched(
      const facebook::react::ShadowView& view, const Touch& touch) const;

  void schedulerShouldRenderTransactions(
      const std::shared_ptr<const facebook::react::MountingCoordinator>& coordinator) override;

  void schedulerDidDispatchCommand(
      const facebook::react::ShadowView& view,
      const std::string& name,
      const folly::dynamic& arguments) override;

  void schedulerDidSendAccessibilityEvent(
      const facebook::react::ShadowView& view, const std::string& type) override;

  // An animation changed a view, without a commit. Only called on the thread that
  // takes transactions.
  void schedulerShouldSynchronouslyUpdateViewOnUIThread(
      facebook::react::Tag tag, const folly::dynamic& props) override;

  // Told while a transaction is taken.
  void onAnimationStarted() override;
  void onAllAnimationsComplete() override;

  // The app's tree is taken when it should be shown, not on every commit.
  void schedulerDidFinishTransaction(
      const std::shared_ptr<const facebook::react::MountingCoordinator>&) override {}

  void schedulerDidSetIsJSResponder(
      const facebook::react::ShadowView& view,
      bool isResponder,
      bool blocksScrolling) override;

  // These belong to features that are off, or that no component uses yet.
  void schedulerShouldMergeReactRevision(facebook::react::SurfaceId) override {}
  void schedulerDidRequestPreliminaryViewAllocation(const facebook::react::ShadowNode&) override {}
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
  std::shared_ptr<WindowSizes> windowSizes_;
  std::shared_ptr<Choreographer> choreographer_;
  std::shared_ptr<AnimatedCommits> animatedCommits_;
  std::shared_ptr<const facebook::react::ContextContainer> context_;
  // Changes transactions so that views move to where they should be.
  std::shared_ptr<facebook::react::LayoutAnimationDriver> layoutAnimations_;
  bool isLayoutAnimated_{};
  // The windows whose views still have the old colors.
  std::unordered_set<facebook::react::SurfaceId> recolored_;
  facebook::react::Scheduler scheduler_;
  // One for each window, and the one for errors once there were any.
  std::vector<std::unique_ptr<facebook::react::SurfaceHandler>> surfaces_;

  // The mounted views, as last drawn.
  std::unordered_map<facebook::react::Tag, facebook::react::ShadowView> views_;
  // Those that hear of every movement of the mouse.
  std::unordered_set<facebook::react::Tag> moveListeners_;
  // The last view React Native heard was under the mouse.
  facebook::react::Tag hoveredTag_{};

  // What an animation set a property to, and when.
  struct AnimatedValue {
    folly::dynamic value;
    facebook::react::TelemetryTimePoint time;
  };
  // By property. Kept until a commit that has them is mounted.
  std::unordered_map<facebook::react::Tag, std::map<std::string, AnimatedValue>> animated_;
  // Those that changed since the last transaction.
  std::unordered_set<facebook::react::Tag> changed_;

  // What JavaScript told views to do since the last transaction.
  std::mutex commandsMutex_;
  struct Command {
    facebook::react::SurfaceId window;
    std::function<void(Transaction&)> run;
  };
  std::vector<Command> commands_;
  struct ActiveTouch {
    // The touched view's. Kept even if the view goes, because JavaScript has to see
    // the end of every touch.
    facebook::react::SharedTouchEventEmitter emitter;
    facebook::react::Touch point;
  };
  // By finger.
  std::map<int32_t, ActiveTouch> touches_;
  // JavaScript changes it on its own thread.
  std::atomic<facebook::react::Tag> scrollBlocker_{0};
};

} // namespace thinpane
