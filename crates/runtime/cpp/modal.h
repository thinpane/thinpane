#pragma once

#include <atomic>

#include <react/renderer/components/modal/ModalHostViewShadowNode.h>
#include <react/renderer/core/ConcreteComponentDescriptor.h>
#include <react/renderer/mounting/ShadowView.h>

namespace host {

enum class ModalAnimation : std::uint8_t;

// The window's in logical pixels, which modals cover.
using WindowSize = std::atomic<facebook::react::Size>;

// How the descriptor finds it.
extern const char WindowSizeKey[];

// React Native's own one only knows how large the window is on phones.
class ModalComponentDescriptor final
    : public facebook::react::ConcreteComponentDescriptor<
          facebook::react::ModalHostViewShadowNode> {
 public:
  using ConcreteComponentDescriptor::ConcreteComponentDescriptor;

  facebook::react::State::Shared createInitialState(
      const facebook::react::Props::Shared& props,
      const facebook::react::ShadowNodeFamily::Shared& family) const override;

 protected:
  void adopt(facebook::react::ShadowNode& node) const override;
};

inline bool isModal(const facebook::react::ShadowView& view) {
  return view.componentHandle == facebook::react::ModalHostViewShadowNode::Handle();
}

// The others are only for modals.
ModalAnimation toModalAnimation(const facebook::react::ShadowView& view);

const facebook::react::ModalHostViewEventEmitter& modalEmitter(
    const facebook::react::ShadowView& view);

// Lays it out again if it has another size.
void resizeModal(const facebook::react::ShadowView& view, facebook::react::Size size);

} // namespace host
