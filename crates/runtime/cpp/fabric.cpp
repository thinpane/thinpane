#include "fabric.h"

#include <react/renderer/components/text/ParagraphComponentDescriptor.h>
#include <react/renderer/components/text/RawTextComponentDescriptor.h>
#include <react/renderer/components/text/TextComponentDescriptor.h>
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

std::unique_ptr<const react::ComponentDescriptorProviderRegistry> makeComponents() {
  auto components = std::make_unique<react::ComponentDescriptorProviderRegistry>();
  components->add(react::concreteComponentDescriptorProvider<react::ParagraphComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::RawTextComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::TextComponentDescriptor>());
  components->add(react::concreteComponentDescriptorProvider<react::ViewComponentDescriptor>());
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

ViewData toViewData(const react::ShadowView& shadowView) {
  const auto& props = static_cast<const react::BaseViewProps&>(*shadowView.props);
  const auto& frame = shadowView.layoutMetrics.frame;
  const auto radii = props.resolveBorderMetrics(shadowView.layoutMetrics).borderRadii;
  auto toRadius = [](const react::CornerRadii& radius) {
    return CornerRadius{.horizontal = radius.horizontal, .vertical = radius.vertical};
  };
  return ViewData{
      .frame =
          Frame{
              .x = frame.origin.x,
              .y = frame.origin.y,
              .width = frame.size.width,
              .height = frame.size.height,
          },
      .background_color = static_cast<uint32_t>(*props.backgroundColor),
      .opacity = props.opacity,
      .corner_radii =
          CornerRadii{
              .top_left = toRadius(radii.topLeft),
              .top_right = toRadius(radii.topRight),
              .bottom_right = toRadius(radii.bottomRight),
              .bottom_left = toRadius(radii.bottomLeft),
          },
  };
}

} // namespace

Fabric::Fabric(react::ReactInstance& react, std::shared_ptr<rust::Box<Events>> events)
    : events_(std::move(events)),
      components_(makeComponents()),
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

void Fabric::takeTransaction(Transaction& transaction) const {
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
        transaction.create(newView.tag);
        break;
      case react::ShadowViewMutation::Delete:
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
