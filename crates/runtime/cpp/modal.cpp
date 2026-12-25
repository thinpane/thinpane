#include "modal.h"

#include <memory>

#include "runtime/src/bridge.rs.h"

namespace host {

namespace react = facebook::react;

namespace {

using State = react::ModalHostViewShadowNode::ConcreteState;

} // namespace

const char WindowSizeKey[] = "WindowSize";

react::State::Shared ModalComponentDescriptor::createInitialState(
    const react::Props::Shared&, const react::ShadowNodeFamily::Shared& family) const {
  const auto window = contextContainer_->at<std::shared_ptr<const WindowSize>>(WindowSizeKey);
  return std::make_shared<State>(
      std::make_shared<const react::ModalHostViewState>(window->load()), family);
}

void ModalComponentDescriptor::adopt(react::ShadowNode& node) const {
  auto& modal = static_cast<react::ModalHostViewShadowNode&>(node);
  modal.setSize(modal.getStateData().screenSize);
  modal.setPositionType(YGPositionTypeAbsolute);
  ConcreteComponentDescriptor::adopt(node);
}

ModalAnimation toModalAnimation(const react::ShadowView& view) {
  switch (static_cast<const react::ModalHostViewProps&>(*view.props).animationType) {
    case react::ModalHostViewAnimationType::None:
      return ModalAnimation::None;
    case react::ModalHostViewAnimationType::Fade:
      return ModalAnimation::Fade;
    case react::ModalHostViewAnimationType::Slide:
      return ModalAnimation::Slide;
  }
}

const react::ModalHostViewEventEmitter& modalEmitter(const react::ShadowView& view) {
  return static_cast<const react::ModalHostViewEventEmitter&>(*view.eventEmitter);
}

void resizeModal(const react::ShadowView& view, react::Size size) {
  const auto& state = static_cast<const State&>(*view.state);
  if (state.getData().screenSize != size) {
    state.updateState(react::ModalHostViewState(size));
  }
}

} // namespace host
