#include "fabric.h"

#include <algorithm>
#include <optional>

#include <react/renderer/animations/LayoutAnimationDriver.h>
#include <react/renderer/componentregistry/componentNameByReactViewName.h>
#include <react/renderer/components/FBReactNativeSpec/ComponentDescriptors.h>
#include <react/renderer/components/image/ImageComponentDescriptor.h>
#include <react/renderer/components/text/ParagraphComponentDescriptor.h>
#include <react/renderer/components/text/RawTextComponentDescriptor.h>
#include <react/renderer/components/text/TextComponentDescriptor.h>
#include <react/renderer/components/unimplementedview/UnimplementedViewComponentDescriptor.h>
#include <react/renderer/components/view/ViewComponentDescriptor.h>
#include <react/renderer/runtimescheduler/RuntimeScheduler.h>

#include "accessibility.h"
#include "app_components.h"
#include "dragging.h"
#include "image_view.h"
#include "modal.h"
#include "reading_order.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "scroll_view.h"
#include "selectable_text.h"
#include "text_input.h"
#include "text_links.h"
#include "view_data.h"
#include "window.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

// React Native gives root views tags that end in 1. Errors are shown in the main window.
constexpr react::SurfaceId kErrorsSurface = 11;

react::SurfaceId windowOf(react::SurfaceId surface) {
  return surface == kErrorsSurface ? kMainWindow : surface;
}

// Sends events to JavaScript as soon as there are any. Those that arrive before
// JavaScript gets to them are handled together.
class ImmediateEventBeat final : public react::EventBeat {
 public:
  using EventBeat::EventBeat;

  void request() const override {
    EventBeat::request();
    induce();
  }
};

const std::vector<react::ComponentDescriptorProvider>& supportedComponents() {
  static const std::vector components = {
      react::concreteComponentDescriptorProvider<
          react::AndroidSwipeRefreshLayoutComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<react::ImageComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<react::ParagraphComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<react::RawTextComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<react::TextComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<react::ViewComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<ModalComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<ScrollViewComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<SelectableTextComponentDescriptor>(),
      react::concreteComponentDescriptorProvider<TextInputComponentDescriptor>(),
  };
  return components;
}

// Shows a component we don't have as a plain view, and says so. React Native asks
// for each one once.
void addUnsupported(
    const react::ComponentDescriptorProviderRegistry& components,
    const rust::Box<Events>& events,
    react::ComponentName name) {
  constexpr uint32_t kErrorLevel = 3;
  events->log(
      kErrorLevel,
      std::string("The native component ") + name +
          " isn't supported yet, so it's shown as a plain view.");
  // The handle and the name point into the flavor, which the provider keeps.
  auto flavor = std::make_shared<const std::string>(name);
  components.add({
      .handle = reinterpret_cast<react::ComponentHandle>(flavor->c_str()),
      .name = flavor->c_str(),
      .flavor = flavor,
      .constructor =
          react::concreteComponentDescriptorConstructor<react::UnimplementedViewComponentDescriptor>,
  });
}

std::unique_ptr<const react::ComponentDescriptorProviderRegistry> makeComponents(
    std::shared_ptr<rust::Box<Events>> events,
    const std::shared_ptr<const rust::Box<AppComponents>>& appComponents) {
  auto components = std::make_unique<react::ComponentDescriptorProviderRegistry>();
  for (const auto& component : supportedComponents()) {
    components->add(component);
  }
  for (const auto& name : (*appComponents)->names()) {
    components->add(appComponentProvider(std::string(name), appComponents, events));
  }
  components->setComponentDescriptorProviderRequest(
      [&components = *components, events = std::move(events)](react::ComponentName name) {
        addUnsupported(components, *events, name);
      });
  return components;
}

std::shared_ptr<const react::ContextContainer> makeContext(
    react::ReactInstance& react,
    const std::shared_ptr<const TextLayouts>& textLayouts,
    const std::shared_ptr<const WindowSizes>& windowSizes) {
  auto context = std::make_shared<react::ContextContainer>();
  context->insert(
      react::RuntimeSchedulerKey,
      std::weak_ptr<react::RuntimeScheduler>(react.getRuntimeScheduler()));
  context->insert(
      react::TextLayoutManagerKey,
      std::static_pointer_cast<const react::TextLayoutManager>(textLayouts));

  context->insert(WindowSizesKey, windowSizes);
  return context;
}

react::SchedulerToolbox makeToolbox(
    react::ReactInstance& react,
    const react::ComponentDescriptorProviderRegistry& components,
    const std::shared_ptr<const react::ContextContainer>& context,
    const std::shared_ptr<Choreographer>& choreographer,
    const std::shared_ptr<AnimatedCommits>& animatedCommits) {
  react::SchedulerToolbox toolbox;
  toolbox.contextContainer = context;
  toolbox.componentRegistryFactory = [&components](
                                         const auto& eventDispatcher, const auto& contextContainer) {
    return components.createComponentDescriptorRegistry(
        {.eventDispatcher = eventDispatcher,
         .contextContainer = contextContainer,
         .flavor = nullptr});
  };
  toolbox.bridgelessBindingsExecutor = react.getUnbufferedRuntimeExecutor();
  toolbox.runtimeExecutor = react.getBufferedRuntimeExecutor();
  toolbox.eventBeatFactory = [runtimeScheduler = react.getRuntimeScheduler()](auto owner) {
    return std::make_unique<ImmediateEventBeat>(std::move(owner), *runtimeScheduler);
  };
  toolbox.animationChoreographer = choreographer;
  toolbox.commitHooks = {animatedCommits};
  return toolbox;
}

react::Size toSize(const WindowMetrics& metrics) {
  return {.width = metrics.width, .height = metrics.height};
}

react::LayoutConstraints toConstraints(const WindowMetrics& metrics) {
  const auto size = toSize(metrics);
  return {
      .minimumSize = size,
      .maximumSize = size,
      .layoutDirection = metrics.direction == LayoutDirection::LeftToRight
          ? react::LayoutDirection::LeftToRight
          : react::LayoutDirection::RightToLeft,
  };
}

react::LayoutContext toContext(const WindowMetrics& metrics) {
  return {
      .pointScaleFactor = metrics.scale,
      .swapLeftAndRightInRTL = metrics.direction == LayoutDirection::Mirrored,
      .fontSizeMultiplier = metrics.font_scale,
  };
}

Offset toOffset(const react::Point& point) {
  return {.x = point.x, .y = point.y};
}

react::ScrollEvent toScrollEvent(const react::ShadowView& view, const Offset& offset) {
  react::ScrollEvent event;
  event.contentSize = scrollViewState(view).getContentSize();
  event.contentOffset = {.x = offset.x, .y = offset.y};
  event.containerSize = view.layoutMetrics.frame.size;
  event.zoomScale = 1;
  // What takes over a press cancels it by itself, as on Android.
  event.responderIgnoreScroll = true;
  return event;
}

const react::ScrollViewEventEmitter& scrollViewEmitter(const react::ShadowView& view) {
  return static_cast<const react::ScrollViewEventEmitter&>(*view.eventEmitter);
}

const react::ImageEventEmitter& imageEmitter(const react::ShadowView& view) {
  return static_cast<const react::ImageEventEmitter&>(*view.eventEmitter);
}

bool hearsMoves(const react::ShadowView& view) {
  using Event = react::ViewEvents::Offset;
  const auto& events = static_cast<const react::ViewProps&>(*view.props).events;
  return events[Event::PointerMove] || events[Event::PointerMoveCapture];
}

// Only for text.
const react::ParagraphState& getParagraph(const react::ShadowView& view) {
  return static_cast<const react::ParagraphShadowNode::ConcreteState&>(*view.state).getData();
}

} // namespace

Fabric::Fabric(
    react::ReactInstance& react,
    std::shared_ptr<rust::Box<Events>> events,
    rust::Box<TextContext> textContext,
    std::shared_ptr<const rust::Box<AppComponents>> appComponents)
    : events_(std::move(events)),
      components_(makeComponents(events_, appComponents)),
      textLayouts_(std::make_shared<const TextLayouts>(std::move(textContext))),
      windowSizes_(std::make_shared<WindowSizes>()),
      choreographer_(
          std::make_shared<Choreographer>([events = events_] { (*events)->frame_requested(); })),
      animatedCommits_(std::make_shared<AnimatedCommits>()),
      context_(makeContext(react, textLayouts_, windowSizes_)),
      layoutAnimations_(
          std::make_shared<react::LayoutAnimationDriver>(
              react.getBufferedRuntimeExecutor(),
              context_,
              static_cast<react::LayoutAnimationStatusDelegate*>(this))),
      scheduler_(
          makeToolbox(react, *components_, context_, choreographer_, animatedCommits_),
          layoutAnimations_.get(),
          this) {}

bool Fabric::hasComponent(const std::string& name) {
  const auto nativeName = react::componentNameByReactViewName(name);
  return std::ranges::any_of(supportedComponents(), [&](const auto& component) {
    return component.name == nativeName;
  });
}

void Fabric::start(const std::string& app, const WindowMetrics& metrics) {
  startSurface(app, kMainWindow, metrics);
}

void Fabric::open(react::SurfaceId window, const WindowMetrics& metrics) {
  // Without a name, React Native doesn't look for a component to show in it.
  startSurface("", window, metrics);
}

void Fabric::close(react::SurfaceId window) {
  auto surface = std::ranges::find_if(
      surfaces_, [&](const auto& surface) { return surface->getSurfaceId() == window; });
  if (surface == surfaces_.end()) {
    return;
  }
  (*surface)->stop();
  scheduler_.unregisterSurface(**surface);
  surfaces_.erase(surface);
  windowSizes_->remove(window);
  animatedCommits_->forget(window);
  recolored_.erase(window);
  // What's left if the last transaction wasn't taken.
  std::erase_if(views_, [&](const auto& entry) {
    const auto& [tag, view] = entry;
    if (view.surfaceId != window) {
      return false;
    }
    moveListeners_.erase(tag);
    animated_.erase(tag);
    changed_.erase(tag);
    return true;
  });
  std::lock_guard lock(commandsMutex_);
  std::erase_if(commands_, [&](const auto& command) { return command.window == window; });
}

void Fabric::startErrors(const WindowMetrics& metrics) {
  const auto isStarted = std::ranges::any_of(
      surfaces_, [](const auto& surface) { return surface->getSurfaceId() == kErrorsSurface; });
  if (!isStarted) {
    startSurface("LogBox", kErrorsSurface, metrics);
  }
}

void Fabric::startSurface(
    const std::string& name, react::SurfaceId id, const WindowMetrics& metrics) {
  windowSizes_->set(id, toSize(metrics));
  auto& surface = *surfaces_.emplace_back(std::make_unique<react::SurfaceHandler>(name, id));
  scheduler_.registerSurface(surface);
  surface.constraintLayout(toConstraints(metrics), toContext(metrics));
  surface.start();
  surface.getMountingCoordinator()->setMountingOverrideDelegate(layoutAnimations_);
}

void Fabric::resize(react::SurfaceId window, const WindowMetrics& metrics) {
  for (const auto& surface : surfaces_) {
    if (windowOf(surface->getSurfaceId()) == window) {
      windowSizes_->set(surface->getSurfaceId(), toSize(metrics));
      surface->constraintLayout(toConstraints(metrics), toContext(metrics));
    }
  }
  for (const auto& [tag, view] : views_) {
    if (isModal(view) && windowOf(view.surfaceId) == window) {
      resizeModal(view, toSize(metrics));
    }
  }
}

void Fabric::recolor() {
  textLayouts_->forget();
  for (const auto& surface : surfaces_) {
    const auto window = windowOf(surface->getSurfaceId());
    if (recolored_.insert(window).second) {
      (*events_)->transaction_ready(window);
    }
  }
}

void Fabric::stop() {
  for (const auto& surface : surfaces_) {
    surface->stop();
    scheduler_.unregisterSurface(*surface);
  }
  surfaces_.clear();
}

void Fabric::schedulerShouldRenderTransactions(
    const std::shared_ptr<const react::MountingCoordinator>& coordinator) {
  (*events_)->transaction_ready(windowOf(coordinator->getSurfaceId()));
}

void Fabric::takeTransaction(react::SurfaceId window, Transaction& transaction) {
  if (surfaces_.empty()) {
    return;
  }
  // Taken first, so that the views they're for are in this transaction or an
  // earlier one.
  std::vector<Command> commands;
  {
    std::lock_guard lock(commandsMutex_);
    auto others = std::ranges::stable_partition(
        commands_, [&](const auto& command) { return command.window == window; });
    commands.assign(
        std::make_move_iterator(commands_.begin()), std::make_move_iterator(others.begin()));
    commands_.erase(commands_.begin(), others.begin());
  }
  for (const auto& surface : surfaces_) {
    if (windowOf(surface->getSurfaceId()) == window) {
      takeMutations(transaction, *surface);
    }
  }
  if (recolored_.erase(window) > 0) {
    // Any view can have them, in many of its properties.
    for (const auto& [tag, view] : views_) {
      if (windowOf(view.surfaceId) == window) {
        if (appComponentProps(view)) {
          // It's made again, with the new ones.
          setProps(tag, folly::dynamic::object());
        }
        transaction.update(tag, toViewData(view));
        setContent(transaction, view);
      }
    }
  }
  std::unordered_set<react::SurfaceId> others;
  std::erase_if(changed_, [&](auto tag) {
    auto entry = views_.find(tag);
    if (entry == views_.end()) {
      return true;
    }
    const auto& view = entry->second;
    if (const auto owner = windowOf(view.surfaceId); owner != window) {
      others.insert(owner);
      return false;
    }
    transaction.update(tag, toViewData(view));
    setElement(transaction, view);
    if (isImage(view)) {
      transaction.set_image(tag, toImage(view));
    } else if (isTextInput(view)) {
      transaction.set_text_input(tag, toTextInput(view));
    }
    return true;
  });
  for (const auto& command : commands) {
    command.run(transaction);
  }
  // Animations run with the frames of one window, whatever they change.
  for (auto other : others) {
    (*events_)->transaction_ready(other);
  }
  if (isLayoutAnimated_) {
    (*events_)->transaction_ready(window);
  }
}

rust::Vec<int32_t> Fabric::readingOrder(react::SurfaceId window) const {
  rust::Vec<int32_t> tags;
  for (const auto& surface : surfaces_) {
    if (windowOf(surface->getSurfaceId()) == window) {
      const auto revision = surface->getMountingCoordinator()->getBaseRevision();
      addInReadingOrder(*revision.rootShadowNode, tags);
    }
  }
  return tags;
}

void Fabric::onAnimationStarted() {
  isLayoutAnimated_ = true;
}

void Fabric::onAllAnimationsComplete() {
  isLayoutAnimated_ = false;
}

void Fabric::takeMutations(Transaction& transaction, const react::SurfaceHandler& surface) {
  const auto surfaceId = surface.getSurfaceId();
  auto pulled = surface.getMountingCoordinator()->pullTransaction();
  if (!pulled) {
    return;
  }
  // Not the transaction's own, as there's one for each frame of layout animations too.
  const auto revision = surface.getMountingCoordinator()->getBaseRevision();
  if (auto start =
          animatedCommits_->startOfLast(surfaceId, revision.telemetry.getCommitEndTime())) {
    for (auto& [tag, values] : animated_) {
      if (views_.at(tag).surfaceId == surfaceId) {
        std::erase_if(values, [&](const auto& value) { return value.second.time < *start; });
      }
    }
    std::erase_if(animated_, [](const auto& entry) { return entry.second.empty(); });
  }
  // Applied once the content is there.
  std::vector<std::pair<react::Tag, react::Point>> offsets;
  std::vector<react::Tag> focused;
  std::unordered_set<react::Tag> withLinks;
  const auto updateLinks = [&](const react::ShadowView& view, bool hadLinks) {
    if (hasLinks(view)) {
      withLinks.insert(view.tag);
    } else if (hadLinks) {
      transaction.set_links(view.tag, {});
    }
  };
  for (const auto& mutation : pulled->getMutations()) {
    const auto& oldView = mutation.oldChildShadowView;
    const auto& newView = mutation.newChildShadowView;
    switch (mutation.type) {
      case react::ShadowViewMutation::Create:
        if (isScrollView(newView) && scrollViewProps(newView).contentOffset != react::Point{}) {
          offsets.emplace_back(newView.tag, scrollViewProps(newView).contentOffset);
        }
        if (isTextInput(newView) && textInputProps(newView).autoFocus) {
          focused.push_back(newView.tag);
        }
        transaction.create(newView.tag);
        setElement(transaction, newView);
        break;
      case react::ShadowViewMutation::Delete:
        views_.erase(oldView.tag);
        moveListeners_.erase(oldView.tag);
        animated_.erase(oldView.tag);
        transaction.delete_view(oldView.tag);
        break;
      case react::ShadowViewMutation::Insert:
        if (isModal(newView)) {
          transaction.set_modal(newView.tag, toModalAnimation(newView));
        }
        transaction.insert(newView.tag, mutation.parentTag, mutation.index, toViewData(newView));
        transaction.set_accessibility(newView.tag, toAccessibility(newView));
        setContent(transaction, newView);
        if (isText(newView)) {
          updateLinks(newView, false);
        }
        if (isModal(newView) && !views_.contains(newView.tag)) {
          // The window may have another size since it was made.
          resizeModal(newView, windowSizes_->get(surfaceId));
          modalEmitter(newView).onShow({});
        }
        mount(newView);
        break;
      case react::ShadowViewMutation::Remove:
        transaction.remove(oldView.tag, mutation.parentTag, mutation.index);
        break;
      case react::ShadowViewMutation::Update:
        if (isModal(newView)) {
          transaction.set_modal(newView.tag, toModalAnimation(newView));
        }
        transaction.update(newView.tag, toViewData(newView));
        if (newView.props != oldView.props) {
          setElement(transaction, newView);
          transaction.set_accessibility(newView.tag, toAccessibility(newView));
        }
        setContent(transaction, newView);
        if (isText(newView) && newView.state != oldView.state) {
          updateLinks(newView, hasLinks(oldView));
        }
        mount(newView);
        if (isScrollView(newView)) {
          const auto& offset = scrollViewProps(newView).contentOffset;
          if (offset != scrollViewProps(oldView).contentOffset) {
            offsets.emplace_back(newView.tag, offset);
          }
        }
        break;
    }
  }
  if (!withLinks.empty()) {
    findNodes(*revision.rootShadowNode, std::move(withLinks), [&](const auto& text) {
      transaction.set_links(text.getTag(), toLinks(text, views_.at(text.getTag())));
    });
  }
  for (const auto& [tag, offset] : offsets) {
    transaction.scroll_to(tag, toOffset(offset), false);
  }
  for (auto tag : focused) {
    transaction.focus(tag);
  }
  scheduler_.reportMount(surfaceId);
}

void Fabric::mount(const react::ShadowView& view) {
  views_.insert_or_assign(view.tag, view);
  if (hearsMoves(view)) {
    moveListeners_.insert(view.tag);
  } else {
    moveListeners_.erase(view.tag);
  }
  auto entry = animated_.find(view.tag);
  if (entry == animated_.end()) {
    return;
  }
  // They changed while this was on its way.
  folly::dynamic props = folly::dynamic::object();
  for (const auto& [name, value] : entry->second) {
    props[name] = value.value;
  }
  setProps(view.tag, props);
}

void Fabric::setProps(react::Tag tag, const folly::dynamic& props) {
  auto& view = views_.at(tag);
  const auto* component =
      scheduler_.findComponentDescriptorByHandle_DO_NOT_USE_THIS_IS_BROKEN(view.componentHandle);
  view.props = component->cloneProps(
      react::PropsParserContext{view.surfaceId, *scheduler_.getContextContainer()},
      view.props,
      react::RawProps(props));
  changed_.insert(tag);
}

void Fabric::schedulerShouldSynchronouslyUpdateViewOnUIThread(
    react::Tag tag, const folly::dynamic& props) {
  // It can be gone, or not here yet.
  if (!views_.contains(tag)) {
    return;
  }
  const auto now = react::telemetryTimePointNow();
  auto& values = animated_[tag];
  for (const auto& [name, value] : props.items()) {
    values.insert_or_assign(name.asString(), AnimatedValue{.value = value, .time = now});
  }
  setProps(tag, props);
}

void Fabric::runAnimations() {
  choreographer_->run();
}

void Fabric::schedulerDidDispatchCommand(
    const react::ShadowView& view, const std::string& name, const folly::dynamic& arguments) {
  std::function<void(Transaction&)> command;
  if (name == "focus") {
    command = [tag = view.tag](Transaction& transaction) { transaction.focus(tag); };
  } else if (name == "blur") {
    command = [tag = view.tag](Transaction& transaction) { transaction.blur(tag); };
  } else if (name == "setTextAndSelection" && isTextInput(view)) {
    auto eventCount = static_cast<int32_t>(arguments[0].asInt());
    // It stays the same without one.
    auto text = arguments[1].isString() ? std::optional(arguments[1].getString()) : std::nullopt;
    auto start = static_cast<int32_t>(arguments[2].asInt());
    auto end = static_cast<int32_t>(arguments[3].asInt());
    command = [tag = view.tag, eventCount, text, start, end](Transaction& transaction) {
      transaction.edit_text(
          tag, eventCount, text.has_value(), rust::String::lossy(text.value_or("")), start, end);
    };
  } else if (!isScrollView(view)) {
    return;
  } else if (name == "scrollTo") {
    auto x = static_cast<float>(arguments[0].asDouble());
    auto y = static_cast<float>(arguments[1].asDouble());
    auto animated = arguments[2].asBool();
    command = [tag = view.tag, x, y, animated](Transaction& transaction) {
      transaction.scroll_to(tag, {.x = x, .y = y}, animated);
    };
  } else if (name == "scrollToEnd") {
    command = [tag = view.tag, animated = arguments[0].asBool()](Transaction& transaction) {
      transaction.scroll_to_end(tag, animated);
    };
  } else if (name == "flashScrollIndicators") {
    command = [tag = view.tag](Transaction& transaction) { transaction.flash_scrollbars(tag); };
  } else {
    return;
  }
  addCommand(view, std::move(command));
}

void Fabric::schedulerDidSendAccessibilityEvent(
    const react::ShadowView& view, const std::string& type) {
  // The others are for Android, which tells screen readers what an app did itself.
  if (type == "focus") {
    addCommand(view, [tag = view.tag](Transaction& transaction) { transaction.point_to(tag); });
  }
}

void Fabric::addCommand(
    const react::ShadowView& view, std::function<void(Transaction&)> command) {
  const auto window = windowOf(view.surfaceId);
  {
    std::lock_guard lock(commandsMutex_);
    commands_.push_back({.window = window, .run = std::move(command)});
  }
  (*events_)->transaction_ready(window);
}

void Fabric::scrolled(react::Tag tag, const Offset& offset) {
  auto entry = views_.find(tag);
  if (entry == views_.end() || !isScrollView(entry->second)) {
    return;
  }
  const auto& view = entry->second;
  using State = ScrollViewShadowNode::ConcreteState;
  static_cast<const State&>(*view.state)
      .updateState([offset = react::Point{.x = offset.x, .y = offset.y}](const State::Data& old) {
        auto data = std::make_shared<State::Data>(old);
        data->contentOffset = offset;
        return data;
      });
  scrollViewEmitter(view).onScroll(toScrollEvent(view, offset));
}

void Fabric::scrollPhaseChanged(react::Tag tag, ScrollPhase phase, const Offset& offset) {
  auto entry = views_.find(tag);
  if (entry == views_.end() || !isScrollView(entry->second)) {
    return;
  }
  const auto& view = entry->second;
  const auto event = toScrollEvent(view, offset);
  if (phase == ScrollPhase::DragStart) {
    scrollViewEmitter(view).onScrollBeginDrag(event);
  } else if (phase == ScrollPhase::MomentumStart) {
    scrollViewEmitter(view).onMomentumScrollBegin(event);
  } else {
    scrollViewEmitter(view).onMomentumScrollEnd(event);
  }
}

void Fabric::scrollLetGo(
    react::Tag tag, const Offset& offset, const Offset& velocity, const Offset& target) {
  auto entry = views_.find(tag);
  if (entry == views_.end() || !isScrollView(entry->second)) {
    return;
  }
  react::ScrollEndDragEvent event(toScrollEvent(entry->second, offset));
  event.velocity = {.x = velocity.x, .y = velocity.y};
  event.targetContentOffset = {.x = target.x, .y = target.y};
  scrollViewEmitter(entry->second).onScrollEndDrag(event);
}

void Fabric::pulled(react::Tag tag, float distance, bool isOver) {
  if (auto view = views_.find(tag); view != views_.end()) {
    using Category = react::RawEvent::Category;
    view->second.eventEmitter->dispatchEvent(
        "pull",
        folly::dynamic::object("distance", distance)("isOver", isOver),
        isOver ? Category::Discrete : Category::Continuous);
  }
}

const react::ShadowView* Fabric::findImage(react::Tag tag) const {
  auto entry = views_.find(tag);
  return entry != views_.end() && isImage(entry->second) ? &entry->second : nullptr;
}

void Fabric::imageLoading(react::Tag tag) {
  if (const auto* view = findImage(tag)) {
    imageEmitter(*view).onLoadStart();
  }
}

void Fabric::imageProgressed(react::Tag tag, uint64_t loaded, uint64_t total) {
  if (const auto* view = findImage(tag)) {
    auto progress = static_cast<double>(loaded) / static_cast<double>(total);
    imageEmitter(*view).onProgress(
        progress, static_cast<int64_t>(loaded), static_cast<int64_t>(total));
  }
}

void Fabric::imageLoaded(
    react::Tag tag, const std::string& uri, uint32_t width, uint32_t height) {
  if (const auto* view = findImage(tag)) {
    auto source = imageState(*view).getImageSource();
    source.size = {.width = static_cast<float>(width), .height = static_cast<float>(height)};
    source.scale = 1;
    imageEmitter(*view).onLoad(source);
    imageEmitter(*view).onLoadEnd();
  } else if (auto entry = views_.find(tag);
             entry != views_.end() && appComponentProps(entry->second)) {
    entry->second.eventEmitter->dispatchEvent(
        "load",
        folly::dynamic::object(
            "source", folly::dynamic::object("uri", uri)("width", width)("height", height)));
  }
}

void Fabric::imageFailed(react::Tag tag, const std::string& reason, uint16_t status) {
  if (const auto* view = findImage(tag)) {
    imageEmitter(*view).onError({.error = reason, .responseCode = status});
    imageEmitter(*view).onLoadEnd();
  }
}

const react::ShadowView& Fabric::findTouched(const react::ShadowView& view, const Touch& touch)
    const {
  if (!isText(view)) {
    return view;
  }
  // Text inside other text isn't a view of its own.
  const auto& origin = view.layoutMetrics.getContentFrame().origin;
  const auto& string = getParagraph(view).attributedString;
  auto layout = getTextLayout(view);
  auto run = (*layout)->run_at(touch.local_x - origin.x, touch.local_y - origin.y);
  if (run < 0) {
    return view;
  }
  // An ellipsis can be next to a view.
  const auto& fragment = string.getFragments()[run];
  return fragment.isAttachment() ? view : fragment.parentShadowView;
}

void Fabric::touch(const Touch& touch) {
  if (touch.phase == TouchPhase::Start) {
    auto view = views_.find(touch.target);
    if (view == views_.end()) {
      return;
    }
    const auto& target = findTouched(view->second, touch);
    auto& started = touches_[touch.finger];
    started.emitter = std::static_pointer_cast<const react::TouchEventEmitter>(target.eventEmitter);
    started.point.identifier = touch.finger;
    started.point.target = target.tag;
  }
  auto active = touches_.find(touch.finger);
  if (active == touches_.end()) {
    return;
  }
  auto& point = active->second.point;
  point.pagePoint = {.x = touch.x, .y = touch.y};
  point.offsetPoint = {.x = touch.local_x, .y = touch.local_y};
  // Wayland doesn't tell windows where they are on the screen.
  point.screenPoint = point.pagePoint;
  point.timeStamp = react::HighResTimeStamp::now();

  const auto changed = active->second;
  // A touch that has ended is no longer among the current ones.
  if (touch.phase == TouchPhase::End || touch.phase == TouchPhase::Cancel) {
    touches_.erase(active);
  }
  react::TouchEvent event;
  event.changedTouches.insert(changed.point);
  for (const auto& [finger, other] : touches_) {
    event.touches.insert(other.point);
    if (other.point.target == changed.point.target) {
      event.targetTouches.insert(other.point);
    }
  }
  switch (touch.phase) {
    case TouchPhase::Start:
      changed.emitter->onTouchStart(std::move(event));
      break;
    case TouchPhase::Move:
      // This replaces a movement that JavaScript hasn't heard of yet, which may have
      // been of another finger on the same view.
      event.changedTouches = event.targetTouches;
      changed.emitter->onTouchMove(std::move(event));
      break;
    case TouchPhase::End:
      changed.emitter->onTouchEnd(std::move(event));
      break;
    case TouchPhase::Cancel:
      changed.emitter->onTouchCancel(std::move(event));
      break;
  }
}

react::SharedTouchEventEmitter Fabric::outermostEmitter(react::SurfaceId window) const {
  react::SharedTouchEventEmitter emitter;
  scheduler_.getUIManager()->getShadowTreeRegistry().visit(window, [&](const auto& tree) {
    const auto& views = tree.getCurrentRevision().rootShadowNode->getChildren();
    if (!views.empty()) {
      emitter = std::static_pointer_cast<const react::TouchEventEmitter>(
          views.front()->getEventEmitter());
    }
  });
  return emitter;
}

void Fabric::schedulerDidSetIsJSResponder(
    const react::ShadowView& view, bool isResponder, bool blocksScrolling) {
  if (isResponder) {
    scrollBlocker_ = blocksScrolling ? view.tag : 0;
  } else if (scrollBlocker_ == view.tag) {
    scrollBlocker_ = 0;
  }
}

react::Tag Fabric::scrollBlocker() const {
  return scrollBlocker_;
}

void Fabric::pointer(const PointerEvent& pointer) {
  if (pointer.finger == 0) {
    // Mice move up to a thousand times a second, so don't wake JavaScript for what
    // nobody notices. While a button is held, a view can capture the mouse.
    if (pointer.action == PointerAction::Move && pointer.target == hoveredTag_ &&
        pointer.buttons == 0 && pointer.button < 0 && moveListeners_.empty()) {
      return;
    }
    const bool isOut =
        pointer.action == PointerAction::Leave || pointer.action == PointerAction::Cancel;
    hoveredTag_ = isOut ? 0 : pointer.target;
  }

  // React Native needs a view for every event. When there's none under it, the window's
  // outermost one hears of buttons, and stands in for the others when all are left.
  auto view = views_.find(pointer.target);
  const bool isRoot = view == views_.end() || view->second.surfaceId == pointer.target;
  auto emitter = isRoot
      ? outermostEmitter(pointer.target)
      : std::static_pointer_cast<const react::TouchEventEmitter>(view->second.eventEmitter);
  if (!emitter) {
    return;
  }

  react::PointerEvent event{};
  // Every mouse is the same pointer, like in browsers.
  event.pointerId = 1 + pointer.finger;
  event.pointerType = pointer.finger == 0 ? "mouse" : "touch";
  event.isPrimary = pointer.is_primary;
  event.pressure = pointer.buttons == 0 ? 0 : 0.5F;
  event.clientPoint = {.x = pointer.x, .y = pointer.y};
  // Wayland doesn't tell windows where they are on the screen.
  event.screenPoint = event.clientPoint;
  event.offsetPoint = {.x = pointer.local_x, .y = pointer.local_y};
  event.width = 1;
  event.height = 1;
  event.button = pointer.button;
  event.buttons = pointer.buttons;
  event.ctrlKey = pointer.modifiers.ctrl;
  event.shiftKey = pointer.modifiers.shift;
  event.altKey = pointer.modifiers.alt;
  event.metaKey = pointer.modifiers.meta;
  event.timeStamp = react::HighResTimeStamp::now();
  switch (pointer.action) {
    case PointerAction::Move:
      emitter->onPointerMove(std::move(event));
      break;
    case PointerAction::Down:
      emitter->onPointerDown(std::move(event));
      break;
    case PointerAction::Up:
      emitter->onPointerUp(std::move(event));
      break;
    case PointerAction::Click:
      event.detail = 1;
      emitter->onClick(std::move(event));
      break;
    case PointerAction::Enter:
      emitter->onPointerEnter(std::move(event));
      break;
    case PointerAction::Leave:
      emitter->onPointerLeave(std::move(event));
      break;
    case PointerAction::Cancel:
      emitter->onPointerCancel(std::move(event));
      break;
  }
}

void Fabric::focusChanged(react::Tag tag, bool isFocused) {
  // It may be gone, and then JavaScript doesn't expect to hear of it.
  auto view = views_.find(tag);
  if (view == views_.end()) {
    return;
  }
  const auto& emitter = static_cast<const react::ViewEventEmitter&>(*view->second.eventEmitter);
  if (isFocused) {
    emitter.onFocus();
  } else {
    emitter.onBlur();
  }
}

void Fabric::copyRows(react::Tag list, const SelectedRows& rows, bool isShared) {
  if (auto view = views_.find(list); view != views_.end()) {
    auto toId = [](bool isPastAll, const rust::String& id) {
      return isPastAll ? folly::dynamic(nullptr) : folly::dynamic(std::string(id));
    };
    view->second.eventEmitter->dispatchEvent(
        "copyRows",
        folly::dynamic::object("first", toId(rows.from_start, rows.first))(
            "before", std::string(rows.before))("last", toId(rows.to_end, rows.last))(
            "after", std::string(rows.after))("isShared", isShared),
        react::RawEvent::Category::Discrete);
  }
}

void Fabric::rowsUnmounted(react::Tag list, rust::Slice<const rust::String> ids) {
  if (auto view = views_.find(list); view != views_.end()) {
    auto array = folly::dynamic::array();
    for (const auto& id : ids) {
      array.push_back(std::string(id));
    }
    view->second.eventEmitter->dispatchEvent(
        "rowsUnmounted",
        folly::dynamic::object("ids", std::move(array)),
        react::RawEvent::Category::Discrete);
  }
}

std::unique_ptr<Elements> Fabric::elements() const {
  return findElementsIn(scheduler_.getUIManager()->getShadowTreeRegistry());
}

void Fabric::press(react::Tag tag) {
  if (auto view = views_.find(tag); view != views_.end()) {
    thinpane::press(*view->second.eventEmitter);
  }
}

void Fabric::requestClose(react::Tag tag) {
  if (auto view = views_.find(tag); view != views_.end() && isModal(view->second)) {
    modalEmitter(view->second).onRequestClose({});
  }
}

void Fabric::activate(react::Tag tag) {
  if (auto view = views_.find(tag); view != views_.end()) {
    thinpane::activate(view->second);
    return;
  }
  for (const auto& surface : surfaces_) {
    const auto revision = surface->getMountingCoordinator()->getBaseRevision();
    findNodes(*revision.rootShadowNode, {tag}, [](const auto& link) {
      thinpane::press(*link.getEventEmitter());
    });
  }
}

void Fabric::accessibilityAction(react::Tag tag, const std::string& name) {
  if (auto view = views_.find(tag); view != views_.end()) {
    static_cast<const react::ViewEventEmitter&>(*view->second.eventEmitter)
        .onAccessibilityAction(name);
  }
}

void Fabric::key(react::Tag tag, const KeyPress& key) {
  if (auto view = views_.find(tag); view != views_.end()) {
    view->second.eventEmitter->dispatchEvent(
        key.is_down ? "keyDown" : "keyUp",
        folly::dynamic::object("key", std::string(key.key))("code", std::string(key.code))(
            "ctrlKey", key.modifiers.ctrl)("shiftKey", key.modifiers.shift)(
            "altKey", key.modifiers.alt)("metaKey", key.modifiers.meta)("repeat", key.is_repeated)(
            "isComposing", false),
        react::RawEvent::Category::Discrete);
  }
}

react::SharedEventTarget Fabric::rootTarget() const {
  for (const auto& surface : surfaces_) {
    const auto revision = surface->getMountingCoordinator()->getBaseRevision();
    const auto& children = revision.rootShadowNode->getChildren();
    if (!children.empty()) {
      return children.front()->getEventEmitter()->getEventTarget();
    }
  }
  return nullptr;
}

void Fabric::textInput(react::Tag tag, const TextInputEvent& event) {
  if (auto view = views_.find(tag); view != views_.end() && isTextInput(view->second)) {
    reportTextInput(view->second, event);
  }
}

void Fabric::pasted(react::Tag tag, const Paste& paste) {
  if (auto view = views_.find(tag); view != views_.end() && isTextInput(view->second)) {
    reportPaste(view->second, paste);
  }
}

void Fabric::drag(const DragEvent& event, const SharedBlobs& blobs) {
  // Without the view, this lets go of the files.
  auto files = makeFiles(blobs, event.files);
  if (auto view = views_.find(event.target); view != views_.end()) {
    reportDrag(*view->second.eventEmitter, event, std::move(files));
  }
}

void Fabric::setContent(Transaction& transaction, const react::ShadowView& view) const {
  if (isText(view)) {
    setText(transaction, view);
  } else if (isImage(view)) {
    transaction.set_image(view.tag, toImage(view));
  } else if (isTextInput(view)) {
    transaction.set_text_input(view.tag, toTextInput(view));
  }
}

void Fabric::setElement(Transaction& transaction, const react::ShadowView& view) const {
  if (const auto* props = appComponentProps(view); props) {
    transaction.set_element(view.tag, **props->element);
  }
}

void Fabric::setText(Transaction& transaction, const react::ShadowView& view) const {
  const auto color = isSelectableText(view)
      ? static_cast<const SelectableTextProps&>(*view.props).selectionColor
      : react::SharedColor{};
  transaction.set_text(
      view.tag,
      toFrame(view.layoutMetrics.getContentFrame()),
      **getTextLayout(view),
      static_cast<const react::ParagraphProps&>(*view.props).isSelectable,
      color ? static_cast<uint32_t>(*color) : 0,
      toCursors(getParagraph(view).attributedString));
}

TextLayouts::Layout Fabric::getTextLayout(const react::ShadowView& view) const {
  const auto& paragraph = getParagraph(view);
  // The state keeps old attributes if nothing else changes.
  const auto& props = static_cast<const react::ParagraphProps&>(*view.props);
  return textLayouts_->get(
      paragraph.attributedString,
      props.paragraphAttributes,
      paragraph.layoutSize,
      view.layoutMetrics.pointScaleFactor);
}

} // namespace thinpane
