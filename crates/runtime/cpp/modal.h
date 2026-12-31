#pragma once

#include <mutex>
#include <unordered_map>

#include <react/renderer/components/modal/ModalHostViewShadowNode.h>
#include <react/renderer/core/ConcreteComponentDescriptor.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

enum class ModalAnimation : std::uint8_t;

// How large the window of each surface is in logical pixels, which modals cover. They're
// made on JavaScript's thread.
class WindowSizes {
 public:
  void set(facebook::react::SurfaceId surface, facebook::react::Size size);
  facebook::react::Size get(facebook::react::SurfaceId surface) const;
  void remove(facebook::react::SurfaceId surface);

 private:
  mutable std::mutex mutex_;
  std::unordered_map<facebook::react::SurfaceId, facebook::react::Size> sizes_;
};

// How the descriptor finds them.
extern const char WindowSizesKey[];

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

} // namespace thinpane
