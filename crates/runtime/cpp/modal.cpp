#include "modal.h"

#include <memory>

#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

using State = react::ModalHostViewShadowNode::ConcreteState;

} // namespace

const char WindowSizesKey[] = "WindowSizes";

void WindowSizes::set(react::SurfaceId surface, react::Size size) {
  std::lock_guard lock(mutex_);
  sizes_[surface] = size;
}

react::Size WindowSizes::get(react::SurfaceId surface) const {
  std::lock_guard lock(mutex_);
  // The window may have closed.
  auto size = sizes_.find(surface);
  return size == sizes_.end() ? react::Size{} : size->second;
}

void WindowSizes::remove(react::SurfaceId surface) {
  std::lock_guard lock(mutex_);
  sizes_.erase(surface);
}

react::State::Shared ModalComponentDescriptor::createInitialState(
    const react::Props::Shared&, const react::ShadowNodeFamily::Shared& family) const {
  const auto sizes = contextContainer_->at<std::shared_ptr<const WindowSizes>>(WindowSizesKey);
  return std::make_shared<State>(
      std::make_shared<const react::ModalHostViewState>(sizes->get(family->getSurfaceId())), family);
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

} // namespace thinpane
