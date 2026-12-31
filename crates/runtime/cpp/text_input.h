#pragma once

#include <react/renderer/components/textinput/BaseTextInputShadowNode.h>
#include <react/renderer/components/textinput/TextInputEventEmitter.h>
#include <react/renderer/components/textinput/TextInputState.h>
#include <react/renderer/core/ConcreteComponentDescriptor.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

struct TextInput;
struct Paste;
struct TextInputEvent;

// React Native has a version of these for each platform, on top of what's shared. The
// name is what its JavaScript for Android uses.
extern const char TextInputName[];

class TextInputProps final : public facebook::react::BaseTextInputProps {
 public:
  TextInputProps() = default;
  TextInputProps(
      const facebook::react::PropsParserContext& context,
      const TextInputProps& sourceProps,
      const facebook::react::RawProps& rawProps);

  bool secureTextEntry{false};
  bool caretHidden{false};
  bool contextMenuHidden{false};
  bool selectTextOnFocus{false};
};

class TextInputShadowNode final : public facebook::react::BaseTextInputShadowNode<
                                      TextInputName,
                                      TextInputProps,
                                      facebook::react::TextInputEventEmitter,
                                      facebook::react::TextInputState> {
 public:
  using BaseTextInputShadowNode::BaseTextInputShadowNode;

 protected:
  facebook::react::Size measureContent(
      const facebook::react::LayoutContext& context,
      const facebook::react::LayoutConstraints& constraints) const override;
};

class TextInputComponentDescriptor final
    : public facebook::react::ConcreteComponentDescriptor<TextInputShadowNode> {
 public:
  explicit TextInputComponentDescriptor(
      const facebook::react::ComponentDescriptorParameters& parameters);

 protected:
  void adopt(facebook::react::ShadowNode& node) const override;

 private:
  std::shared_ptr<const facebook::react::TextLayoutManager> textLayoutManager_;
};

inline bool isTextInput(const facebook::react::ShadowView& view) {
  return view.componentHandle == TextInputShadowNode::Handle();
}

// These are only for text inputs.
inline const TextInputProps& textInputProps(const facebook::react::ShadowView& view) {
  return static_cast<const TextInputProps&>(*view.props);
}

TextInput toTextInput(const facebook::react::ShadowView& view);

// Tells React Native what the user did.
void reportTextInput(const facebook::react::ShadowView& view, const TextInputEvent& event);
void reportPaste(const facebook::react::ShadowView& view, const Paste& paste);

} // namespace thinpane
