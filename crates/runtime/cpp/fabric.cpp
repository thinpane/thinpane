#include "fabric.h"

#include <algorithm>
#include <cmath>

#include <react/renderer/components/scrollview/ScrollViewComponentDescriptor.h>
#include <react/renderer/components/text/ParagraphComponentDescriptor.h>
#include <react/renderer/components/text/RawTextComponentDescriptor.h>
#include <react/renderer/components/text/TextComponentDescriptor.h>
#include <react/renderer/components/unimplementedview/UnimplementedViewComponentDescriptor.h>
#include <react/renderer/components/view/ViewComponentDescriptor.h>
#include <react/renderer/runtimescheduler/RuntimeScheduler.h>

#include "runtime/src/lib.rs.h"

namespace host {

namespace react = facebook::react;

namespace {

// React Native gives root views tags that end in 1.
constexpr react::SurfaceId kSurfaceId = 1;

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
    std::shared_ptr<rust::Box<Events>> events) {
  auto components = std::make_unique<react::ComponentDescriptorProviderRegistry>();
  components->add(react::concreteComponentDescriptorProvider<react::ParagraphComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::RawTextComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::ScrollViewComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::TextComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::ViewComponentDescriptor>());
  components->setComponentDescriptorProviderRequest(
      [&components = *components, events = std::move(events)](react::ComponentName name) {
        addUnsupported(components, *events, name);
      });
  return components;
}

react::SchedulerToolbox makeToolbox(
    react::ReactInstance& react,
    const react::ComponentDescriptorProviderRegistry& components,
    const std::shared_ptr<const TextLayouts>& textLayouts,
    const std::shared_ptr<Choreographer>& choreographer,
    const std::shared_ptr<AnimatedCommits>& animatedCommits) {
  auto runtimeScheduler = react.getRuntimeScheduler();
  auto context = std::make_shared<react::ContextContainer>();
  context->insert(
      react::RuntimeSchedulerKey, std::weak_ptr<react::RuntimeScheduler>(runtimeScheduler));
  context->insert(
      react::TextLayoutManagerKey,
      std::static_pointer_cast<const react::TextLayoutManager>(textLayouts));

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
  toolbox.eventBeatFactory = [runtimeScheduler](auto owner) {
    return std::make_unique<ImmediateEventBeat>(std::move(owner), *runtimeScheduler);
  };
  toolbox.animationChoreographer = choreographer;
  toolbox.commitHooks = {animatedCommits};
  return toolbox;
}

react::LayoutConstraints toConstraints(const WindowMetrics& metrics) {
  react::Size size{.width = metrics.width, .height = metrics.height};
  return {
      .minimumSize = size,
      .maximumSize = size,
      .layoutDirection = react::LayoutDirection::LeftToRight,
  };
}

react::LayoutContext toContext(const WindowMetrics& metrics) {
  return {.pointScaleFactor = metrics.scale};
}

PointerEvents toPointerEvents(react::PointerEventsMode mode) {
  switch (mode) {
    case react::PointerEventsMode::Auto:
      return PointerEvents::Auto;
    case react::PointerEventsMode::None:
      return PointerEvents::None;
    case react::PointerEventsMode::BoxNone:
      return PointerEvents::BoxNone;
    case react::PointerEventsMode::BoxOnly:
      return PointerEvents::BoxOnly;
  }
}

BorderStyle toBorderStyle(react::BorderStyle style) {
  switch (style) {
    case react::BorderStyle::Solid:
      return BorderStyle::Solid;
    case react::BorderStyle::Dotted:
      return BorderStyle::Dotted;
    case react::BorderStyle::Dashed:
      return BorderStyle::Dashed;
  }
}

BorderStyle toBorderStyle(react::OutlineStyle style) {
  switch (style) {
    case react::OutlineStyle::Solid:
      return BorderStyle::Solid;
    case react::OutlineStyle::Dotted:
      return BorderStyle::Dotted;
    case react::OutlineStyle::Dashed:
      return BorderStyle::Dashed;
  }
}

BlendMode toBlendMode(react::BlendMode mode) {
  switch (mode) {
    case react::BlendMode::Normal:
      return BlendMode::Normal;
    case react::BlendMode::Multiply:
      return BlendMode::Multiply;
    case react::BlendMode::Screen:
      return BlendMode::Screen;
    case react::BlendMode::Overlay:
      return BlendMode::Overlay;
    case react::BlendMode::Darken:
      return BlendMode::Darken;
    case react::BlendMode::Lighten:
      return BlendMode::Lighten;
    case react::BlendMode::ColorDodge:
      return BlendMode::ColorDodge;
    case react::BlendMode::ColorBurn:
      return BlendMode::ColorBurn;
    case react::BlendMode::HardLight:
      return BlendMode::HardLight;
    case react::BlendMode::SoftLight:
      return BlendMode::SoftLight;
    case react::BlendMode::Difference:
      return BlendMode::Difference;
    case react::BlendMode::Exclusion:
      return BlendMode::Exclusion;
    case react::BlendMode::Hue:
      return BlendMode::Hue;
    case react::BlendMode::Saturation:
      return BlendMode::Saturation;
    case react::BlendMode::Color:
      return BlendMode::Color;
    case react::BlendMode::Luminosity:
      return BlendMode::Luminosity;
    case react::BlendMode::PlusLighter:
      return BlendMode::PlusLighter;
  }
}

Repeat toRepeat(react::BackgroundRepeatStyle style) {
  switch (style) {
    case react::BackgroundRepeatStyle::Repeat:
      return Repeat::Repeat;
    case react::BackgroundRepeatStyle::Space:
      return Repeat::Space;
    case react::BackgroundRepeatStyle::Round:
      return Repeat::Round;
    case react::BackgroundRepeatStyle::NoRepeat:
      return Repeat::NoRepeat;
  }
}

Length toLength(const react::ValueUnit& value) {
  return value.unit == react::UnitType::Percent ? Length{.points = 0, .fraction = value.value / 100}
                                                : Length{.points = value.value, .fraction = 0};
}

// A distance from the start or from the end. The end goes first, because React
// Native leaves the start of a background at zero when only the end is given.
Length toPosition(
    const std::optional<react::ValueUnit>& start,
    const std::optional<react::ValueUnit>& end,
    float defaultFraction) {
  if (end) {
    auto length = toLength(*end);
    return {.points = -length.points, .fraction = 1 - length.fraction};
  }
  if (start) {
    return toLength(*start);
  }
  return {.points = 0, .fraction = defaultFraction};
}

GradientDirection toDirection(react::GradientKeyword keyword) {
  switch (keyword) {
    case react::GradientKeyword::ToTopRight:
      return GradientDirection::TopRight;
    case react::GradientKeyword::ToBottomRight:
      return GradientDirection::BottomRight;
    case react::GradientKeyword::ToTopLeft:
      return GradientDirection::TopLeft;
    case react::GradientKeyword::ToBottomLeft:
      return GradientDirection::BottomLeft;
  }
}

RadialSize toRadialSize(react::RadialGradientSize::SizeKeyword keyword) {
  switch (keyword) {
    case react::RadialGradientSize::SizeKeyword::ClosestSide:
      return RadialSize::ClosestSide;
    case react::RadialGradientSize::SizeKeyword::FarthestSide:
      return RadialSize::FarthestSide;
    case react::RadialGradientSize::SizeKeyword::ClosestCorner:
      return RadialSize::ClosestCorner;
    case react::RadialGradientSize::SizeKeyword::FarthestCorner:
      return RadialSize::FarthestCorner;
  }
}

Gradient toGradient(const react::BackgroundImage& image) {
  Gradient gradient{};
  const std::vector<react::ColorStop>* stops = nullptr;
  if (const auto* linear = std::get_if<react::LinearGradient>(&image)) {
    stops = &linear->colorStops;
    if (const auto* angle = std::get_if<react::Float>(&linear->direction)) {
      gradient.direction = GradientDirection::Angle;
      gradient.angle = *angle;
    } else {
      gradient.direction = toDirection(std::get<react::GradientKeyword>(linear->direction));
    }
  } else {
    const auto& radial = std::get<react::RadialGradient>(image);
    stops = &radial.colorStops;
    gradient.direction = radial.shape == react::RadialGradientShape::Circle
        ? GradientDirection::Circle
        : GradientDirection::Ellipse;
    gradient.center_x = toPosition(radial.position.left, radial.position.right, 0.5);
    gradient.center_y = toPosition(radial.position.top, radial.position.bottom, 0.5);
    if (const auto* keyword =
            std::get_if<react::RadialGradientSize::SizeKeyword>(&radial.size.value)) {
      gradient.radial_size = toRadialSize(*keyword);
    } else {
      const auto& radii = std::get<react::RadialGradientSize::Dimensions>(radial.size.value);
      gradient.radial_size = RadialSize::Radii;
      gradient.radius_x = toLength(radii.x);
      gradient.radius_y = toLength(radii.y);
    }
  }
  for (const auto& stop : *stops) {
    gradient.stops.push_back(ColorStop{
        .color = static_cast<uint32_t>(*stop.color),
        .is_hint = !stop.color,
        .has_position = stop.position.unit != react::UnitType::Undefined,
        .position = toLength(stop.position),
    });
  }
  return gradient;
}

// The lists of sizes, positions and repeats start again when they're shorter than
// the list of images.
rust::Vec<Background> toBackgrounds(const react::BaseViewProps& props) {
  auto at = []<typename T>(const std::vector<T>& values, size_t index) {
    return values.empty() ? T{} : values[index % values.size()];
  };
  // Gradients have no size of their own, so the rest is as large as the view.
  auto toSize = [](const std::variant<std::monostate, react::ValueUnit>& size) {
    const auto* length = std::get_if<react::ValueUnit>(&size);
    return length ? toLength(*length) : Length{.points = 0, .fraction = 1};
  };
  rust::Vec<Background> backgrounds;
  for (size_t index = 0; index < props.backgroundImage.size(); index++) {
    const auto size = at(props.backgroundSize, index);
    const auto* lengths = std::get_if<react::BackgroundSizeLengthPercentage>(&size);
    const auto position = at(props.backgroundPosition, index);
    const auto repeat = at(props.backgroundRepeat, index);
    backgrounds.push_back(Background{
        .gradient = toGradient(props.backgroundImage[index]),
        .width = toSize(lengths ? lengths->x : std::monostate{}),
        .height = toSize(lengths ? lengths->y : std::monostate{}),
        .x = toPosition(position.left, position.right, 0),
        .y = toPosition(position.top, position.bottom, 0),
        .repeat_x = toRepeat(repeat.x),
        .repeat_y = toRepeat(repeat.y),
    });
  }
  return backgrounds;
}

// Whether a view that was turned in 3D shows its back: its front no longer points
// towards us. Mirroring a view isn't turning it.
bool facesAway(const react::Transform& transform) {
  const auto& m = transform.matrix;
  const auto front = m[0] * m[5] - m[1] * m[4];
  const auto determinant = m[10] * front + m[6] * (m[1] * m[8] - m[0] * m[9]) +
      m[2] * (m[4] * m[9] - m[5] * m[8]);
  return front * determinant < 0;
}

bool isScrollView(const react::ShadowView& view) {
  return view.componentHandle == react::ScrollViewShadowNode::Handle();
}

const react::ScrollViewProps& scrollViewProps(const react::ShadowView& view) {
  return static_cast<const react::ScrollViewProps&>(*view.props);
}

const react::ScrollViewState& scrollViewState(const react::ShadowView& view) {
  return static_cast<const react::ScrollViewShadowNode::ConcreteState&>(*view.state).getData();
}

Offset toOffset(const react::Point& point) {
  return {.x = point.x, .y = point.y};
}

Scrolling toScrolling(const react::ShadowView& view) {
  Scrolling scrolling{.enabled = false, .keeps_from = -1, .follows_within = -1};
  if (!isScrollView(view)) {
    return scrolling;
  }
  // The content starts after the border on one side, and stops at the other.
  const auto& content = scrollViewState(view).contentBoundingRect;
  const auto& metrics = view.layoutMetrics;
  scrolling.range = {
      .x = std::max(
          content.getMaxX() - (metrics.frame.size.width - metrics.borderWidth.right), 0.0f),
      .y = std::max(
          content.getMaxY() - (metrics.frame.size.height - metrics.borderWidth.bottom), 0.0f),
  };
  const auto& props = scrollViewProps(view);
  scrolling.horizontal = props.horizontal;
  scrolling.enabled = props.scrollEnabled;
  if (const auto& position = props.maintainVisibleContentPosition) {
    scrolling.keeps_from = position->minIndexForVisible;
    scrolling.follows_within = position->autoscrollToTopThreshold.value_or(-1);
  }
  return scrolling;
}

react::ScrollEvent toScrollEvent(const react::ShadowView& view, const Offset& offset) {
  react::ScrollEvent event;
  event.contentSize = scrollViewState(view).getContentSize();
  event.contentOffset = {.x = offset.x, .y = offset.y};
  event.containerSize = view.layoutMetrics.frame.size;
  event.zoomScale = 1;
  return event;
}

const react::ScrollViewEventEmitter& scrollViewEmitter(const react::ShadowView& view) {
  return static_cast<const react::ScrollViewEventEmitter&>(*view.eventEmitter);
}

// Lines and shadows are black unless they're given a color.
uint32_t toDefaultBlack(const react::SharedColor& color) {
  return color ? static_cast<uint32_t>(*color) : 0xff000000;
}

FilterKind toFilterKind(react::FilterType type) {
  switch (type) {
    case react::FilterType::Blur:
      return FilterKind::Blur;
    case react::FilterType::Brightness:
      return FilterKind::Brightness;
    case react::FilterType::Contrast:
      return FilterKind::Contrast;
    case react::FilterType::DropShadow:
      return FilterKind::DropShadow;
    case react::FilterType::Grayscale:
      return FilterKind::Grayscale;
    case react::FilterType::HueRotate:
      return FilterKind::HueRotate;
    case react::FilterType::Invert:
      return FilterKind::Invert;
    case react::FilterType::Opacity:
      return FilterKind::Opacity;
    case react::FilterType::Saturate:
      return FilterKind::Saturate;
    case react::FilterType::Sepia:
      return FilterKind::Sepia;
  }
}

Filter toFilter(const react::FilterFunction& function) {
  Filter filter{.kind = toFilterKind(function.type)};
  if (const auto* shadow = std::get_if<react::DropShadowParams>(&function.parameters)) {
    filter.amount = shadow->standardDeviation;
    filter.offset = {.x = shadow->offsetX, .y = shadow->offsetY};
    filter.color = toDefaultBlack(shadow->color);
  } else {
    filter.amount = std::get<react::Float>(function.parameters);
  }
  return filter;
}

ViewData toViewData(const react::ShadowView& shadowView) {
  const auto& props = static_cast<const react::BaseViewProps&>(*shadowView.props);
  const auto& frame = shadowView.layoutMetrics.frame;
  const auto borders = props.resolveBorderMetrics(shadowView.layoutMetrics);
  const auto& radii = borders.borderRadii;
  auto toRadius = [](const react::CornerRadii& radius) {
    return CornerRadius{.horizontal = radius.horizontal, .vertical = radius.vertical};
  };
  // Whole pixels, so that lines are sharp, and never so thin that they vanish.
  auto toLineWidth = [scale = shadowView.layoutMetrics.pointScaleFactor](react::Float width) {
    return width > 0 ? std::max(std::round(width * scale), 1.0f) / scale : 0;
  };
  rust::Vec<BoxShadow> shadows;
  for (const auto& shadow : props.boxShadow) {
    shadows.push_back(BoxShadow{
        .x = shadow.offsetX,
        .y = shadow.offsetY,
        .blur = shadow.blurRadius,
        .spread = shadow.spreadDistance,
        .color = toDefaultBlack(shadow.color),
        .inset = shadow.inset,
    });
  }
  rust::Vec<Filter> filters;
  for (const auto& function : props.filter) {
    filters.push_back(toFilter(function));
  }
  // Drawing is flat, so the parts of the matrix about depth aren't used.
  const auto transform = props.resolveTransform(shadowView.layoutMetrics);
  const auto& matrix = transform.matrix;
  return ViewData{
      .frame =
          Frame{
              .x = frame.origin.x,
              .y = frame.origin.y,
              .width = frame.size.width,
              .height = frame.size.height,
          },
      .transform =
          Transform{
              .xx = matrix[0],
              .xy = matrix[1],
              .yx = matrix[4],
              .yy = matrix[5],
              .x0 = matrix[12],
              .y0 = matrix[13],
          },
      .hidden = shadowView.layoutMetrics.displayType == react::DisplayType::None ||
          (props.backfaceVisibility == react::BackfaceVisibility::Hidden && facesAway(transform)),
      .background_color = static_cast<uint32_t>(*props.backgroundColor),
      .backgrounds = toBackgrounds(props),
      .shadows = std::move(shadows),
      .filters = std::move(filters),
      .opacity = props.opacity,
      .blend_mode = toBlendMode(props.mixBlendMode),
      .isolated = props.isolation == react::Isolation::Isolate,
      .corner_radii =
          CornerRadii{
              .top_left = toRadius(radii.topLeft),
              .top_right = toRadius(radii.topRight),
              .bottom_right = toRadius(radii.bottomRight),
              .bottom_left = toRadius(radii.bottomLeft),
          },
      .border_widths =
          Edges{
              .left = toLineWidth(borders.borderWidths.left),
              .top = toLineWidth(borders.borderWidths.top),
              .right = toLineWidth(borders.borderWidths.right),
              .bottom = toLineWidth(borders.borderWidths.bottom),
          },
      .border_colors =
          EdgeColors{
              .left = toDefaultBlack(borders.borderColors.left),
              .top = toDefaultBlack(borders.borderColors.top),
              .right = toDefaultBlack(borders.borderColors.right),
              .bottom = toDefaultBlack(borders.borderColors.bottom),
          },
      // React Native has one style for all sides.
      .border_style = toBorderStyle(borders.borderStyles.top),
      .outline =
          Outline{
              .width = toLineWidth(props.outlineWidth),
              .offset = props.outlineOffset,
              .color = toDefaultBlack(props.outlineColor),
              .style = toBorderStyle(props.outlineStyle),
          },
      .clips = props.getClipsContentToBounds(),
      .pointer_events = toPointerEvents(props.pointerEvents),
      .hit_slop =
          Edges{
              .left = props.hitSlop.left,
              .top = props.hitSlop.top,
              .right = props.hitSlop.right,
              .bottom = props.hitSlop.bottom,
          },
      .scrolling = toScrolling(shadowView),
  };
}

} // namespace

Fabric::Fabric(react::ReactInstance& react, std::shared_ptr<rust::Box<Events>> events)
    : events_(std::move(events)),
      components_(makeComponents(events_)),
      textLayouts_(std::make_shared<const TextLayouts>()),
      choreographer_(
          std::make_shared<Choreographer>([events = events_] { (*events)->frame_requested(); })),
      animatedCommits_(std::make_shared<AnimatedCommits>()),
      scheduler_(
          makeToolbox(react, *components_, textLayouts_, choreographer_, animatedCommits_),
          nullptr,
          this) {}

void Fabric::start(const std::string& app, const WindowMetrics& metrics) {
  surface_ = std::make_unique<react::SurfaceHandler>(app, kSurfaceId);
  scheduler_.registerSurface(*surface_);
  surface_->constraintLayout(toConstraints(metrics), toContext(metrics));
  surface_->start();
}

void Fabric::resize(const WindowMetrics& metrics) {
  if (surface_) {
    surface_->constraintLayout(toConstraints(metrics), toContext(metrics));
  }
}

void Fabric::stop() {
  if (surface_) {
    surface_->stop();
    scheduler_.unregisterSurface(*surface_);
    surface_ = nullptr;
  }
}

void Fabric::schedulerShouldRenderTransactions(
    const std::shared_ptr<const react::MountingCoordinator>&) {
  (*events_)->transaction_ready();
}

void Fabric::takeTransaction(Transaction& transaction) {
  if (!surface_) {
    return;
  }
  // Taken first, so that the views they're for are in this transaction or an
  // earlier one.
  std::vector<std::function<void(Transaction&)>> commands;
  {
    std::lock_guard lock(commandsMutex_);
    commands.swap(commands_);
  }
  takeMutations(transaction);
  for (auto tag : changed_) {
    if (auto view = views_.find(tag); view != views_.end()) {
      transaction.update(tag, toViewData(view->second));
    }
  }
  changed_.clear();
  for (const auto& command : commands) {
    command(transaction);
  }
}

void Fabric::takeMutations(Transaction& transaction) {
  auto pulled = surface_->getMountingCoordinator()->pullTransaction();
  if (!pulled) {
    return;
  }
  if (auto start = animatedCommits_->startOfLast(pulled->getTelemetry().getCommitEndTime())) {
    for (auto& [tag, values] : animated_) {
      std::erase_if(values, [&](const auto& value) { return value.second.time < *start; });
    }
    std::erase_if(animated_, [](const auto& entry) { return entry.second.empty(); });
  }
  // Applied once the content is there.
  std::vector<std::pair<react::Tag, react::Point>> offsets;
  for (const auto& mutation : pulled->getMutations()) {
    const auto& oldView = mutation.oldChildShadowView;
    const auto& newView = mutation.newChildShadowView;
    switch (mutation.type) {
      case react::ShadowViewMutation::Create:
        if (isScrollView(newView) && scrollViewProps(newView).contentOffset != react::Point{}) {
          offsets.emplace_back(newView.tag, scrollViewProps(newView).contentOffset);
        }
        transaction.create(newView.tag);
        break;
      case react::ShadowViewMutation::Delete:
        views_.erase(oldView.tag);
        animated_.erase(oldView.tag);
        transaction.delete_view(oldView.tag);
        break;
      case react::ShadowViewMutation::Insert:
        transaction.insert(newView.tag, mutation.parentTag, mutation.index, toViewData(newView));
        setText(transaction, newView);
        mount(newView);
        break;
      case react::ShadowViewMutation::Remove:
        transaction.remove(oldView.tag, mutation.parentTag, mutation.index);
        break;
      case react::ShadowViewMutation::Update:
        transaction.update(newView.tag, toViewData(newView));
        setText(transaction, newView);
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
  for (const auto& [tag, offset] : offsets) {
    transaction.scroll_to(tag, toOffset(offset));
  }
  scheduler_.reportMount(kSurfaceId);
}

void Fabric::mount(const react::ShadowView& view) {
  views_.insert_or_assign(view.tag, view);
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
      react::PropsParserContext{kSurfaceId, *scheduler_.getContextContainer()},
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
  if (!isScrollView(view)) {
    return;
  }
  std::function<void(Transaction&)> command;
  if (name == "scrollTo") {
    auto x = static_cast<float>(arguments[0].asDouble());
    auto y = static_cast<float>(arguments[1].asDouble());
    command = [tag = view.tag, x, y](Transaction& transaction) {
      transaction.scroll_to(tag, {.x = x, .y = y});
    };
  } else if (name == "scrollToEnd") {
    command = [tag = view.tag](Transaction& transaction) { transaction.scroll_to_end(tag); };
  } else {
    return;
  }
  {
    std::lock_guard lock(commandsMutex_);
    commands_.push_back(std::move(command));
  }
  (*events_)->transaction_ready();
}

void Fabric::scrolled(react::Tag tag, const Offset& offset) {
  auto entry = views_.find(tag);
  if (entry == views_.end() || !isScrollView(entry->second)) {
    return;
  }
  const auto& view = entry->second;
  using State = react::ScrollViewShadowNode::ConcreteState;
  static_cast<const State&>(*view.state)
      .updateState([offset = react::Point{.x = offset.x, .y = offset.y}](const State::Data& old) {
        auto data = std::make_shared<State::Data>(old);
        data->contentOffset = offset;
        return data;
      });
  scrollViewEmitter(view).onScroll(toScrollEvent(view, offset));
}

void Fabric::dragged(react::Tag tag, DragPhase phase, const Offset& offset) {
  auto entry = views_.find(tag);
  if (entry == views_.end() || !isScrollView(entry->second)) {
    return;
  }
  const auto& view = entry->second;
  const auto event = toScrollEvent(view, offset);
  if (phase == DragPhase::Start) {
    scrollViewEmitter(view).onScrollBeginDrag(event);
  } else {
    react::ScrollEndDragEvent end(event);
    end.targetContentOffset = event.contentOffset;
    scrollViewEmitter(view).onScrollEndDrag(end);
  }
}

void Fabric::touch(const Touch& touch) {
  if (touch.phase == TouchPhase::Start) {
    auto view = views_.find(touch.target);
    touched_ = view != views_.end()
        ? std::static_pointer_cast<const react::TouchEventEmitter>(view->second.eventEmitter)
        : nullptr;
  }
  if (!touched_) {
    return;
  }

  react::Touch point;
  point.pagePoint = {.x = touch.x, .y = touch.y};
  point.offsetPoint = {.x = touch.local_x, .y = touch.local_y};
  // Wayland doesn't tell windows where they are on the screen.
  point.screenPoint = point.pagePoint;
  point.target = touch.target;
  point.timeStamp = react::HighResTimeStamp::now();

  react::TouchEvent event;
  event.changedTouches.insert(point);
  event.targetTouches.insert(point);
  switch (touch.phase) {
    case TouchPhase::Start:
      event.touches.insert(point);
      touched_->onTouchStart(std::move(event));
      break;
    case TouchPhase::Move:
      event.touches.insert(point);
      touched_->onTouchMove(std::move(event));
      break;
    // A touch that has ended is no longer among the current ones.
    case TouchPhase::End:
      touched_->onTouchEnd(std::move(event));
      touched_ = nullptr;
      break;
    case TouchPhase::Cancel:
      touched_->onTouchCancel(std::move(event));
      touched_ = nullptr;
      break;
  }
}

void Fabric::setText(Transaction& transaction, const react::ShadowView& view) const {
  if (view.componentHandle != react::ParagraphShadowNode::Handle()) {
    return;
  }
  const auto& paragraph =
      static_cast<const react::ParagraphShadowNode::ConcreteState&>(*view.state).getData();
  const auto& origin = view.layoutMetrics.getContentFrame().origin;
  auto layout = textLayouts_->get(
      paragraph.attributedString,
      paragraph.paragraphAttributes,
      paragraph.layoutSize.width,
      view.layoutMetrics.pointScaleFactor);
  transaction.set_text(view.tag, origin.x, origin.y, **layout);
}

} // namespace host
