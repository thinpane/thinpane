#include "fabric.h"

#include <algorithm>
#include <cmath>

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
    const std::shared_ptr<const TextLayouts>& textLayouts) {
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

// Whether a view that was turned in 3D shows its back: its front no longer points
// towards us. Mirroring a view isn't turning it.
bool facesAway(const react::Transform& transform) {
  const auto& m = transform.matrix;
  const auto front = m[0] * m[5] - m[1] * m[4];
  const auto determinant = m[10] * front + m[6] * (m[1] * m[8] - m[0] * m[9]) +
      m[2] * (m[4] * m[9] - m[5] * m[8]);
  return front * determinant < 0;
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
  // Lines are black unless they're given a color.
  auto toLineColor = [](const react::SharedColor& color) {
    return color ? static_cast<uint32_t>(*color) : 0xff000000;
  };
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
      .opacity = props.opacity,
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
              .left = toLineColor(borders.borderColors.left),
              .top = toLineColor(borders.borderColors.top),
              .right = toLineColor(borders.borderColors.right),
              .bottom = toLineColor(borders.borderColors.bottom),
          },
      // React Native has one style for all sides.
      .border_style = toBorderStyle(borders.borderStyles.top),
      .outline =
          Outline{
              .width = toLineWidth(props.outlineWidth),
              .offset = props.outlineOffset,
              .color = toLineColor(props.outlineColor),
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
  };
}

} // namespace

Fabric::Fabric(react::ReactInstance& react, std::shared_ptr<rust::Box<Events>> events)
    : events_(std::move(events)),
      components_(makeComponents(events_)),
      textLayouts_(std::make_shared<const TextLayouts>()),
      scheduler_(makeToolbox(react, *components_, textLayouts_), nullptr, this) {}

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
  auto pulled = surface_->getMountingCoordinator()->pullTransaction();
  if (!pulled) {
    return;
  }
  for (const auto& mutation : pulled->getMutations()) {
    const auto& oldView = mutation.oldChildShadowView;
    const auto& newView = mutation.newChildShadowView;
    switch (mutation.type) {
      case react::ShadowViewMutation::Create:
        emitters_[newView.tag] =
            std::static_pointer_cast<const react::TouchEventEmitter>(newView.eventEmitter);
        transaction.create(newView.tag);
        break;
      case react::ShadowViewMutation::Delete:
        emitters_.erase(oldView.tag);
        transaction.delete_view(oldView.tag);
        break;
      case react::ShadowViewMutation::Insert:
        transaction.insert(newView.tag, mutation.parentTag, mutation.index, toViewData(newView));
        setText(transaction, newView);
        break;
      case react::ShadowViewMutation::Remove:
        transaction.remove(oldView.tag, mutation.parentTag, mutation.index);
        break;
      case react::ShadowViewMutation::Update:
        transaction.update(newView.tag, toViewData(newView));
        setText(transaction, newView);
        break;
    }
  }
  scheduler_.reportMount(kSurfaceId);
}

void Fabric::touch(const Touch& touch) {
  if (touch.phase == TouchPhase::Start) {
    auto emitter = emitters_.find(touch.target);
    touched_ = emitter != emitters_.end() ? emitter->second : nullptr;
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
