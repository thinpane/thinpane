#pragma once

#include <react/renderer/components/text/BaseParagraphComponentDescriptor.h>
#include <react/renderer/components/text/ParagraphShadowNode.h>
#include <react/renderer/mounting/ShadowView.h>

namespace thinpane {

// What React Native's JavaScript uses for a `Text` with `selectable`.
extern const char SelectableTextName[];

// React Native only reads the color on Android.
class SelectableTextProps final : public facebook::react::ParagraphProps {
 public:
  SelectableTextProps() = default;
  SelectableTextProps(
      const facebook::react::PropsParserContext& context,
      const SelectableTextProps& sourceProps,
      const facebook::react::RawProps& rawProps);

  facebook::react::SharedColor selectionColor;
};

// The same as any other `Text`, with those props.
class SelectableTextShadowNode final : public facebook::react::ParagraphShadowNode {
 public:
  using ParagraphShadowNode::ParagraphShadowNode;

  using ConcreteProps = SelectableTextProps;
  using SharedConcreteProps = std::shared_ptr<const SelectableTextProps>;
  using UnsharedConcreteProps = std::shared_ptr<SelectableTextProps>;

  static facebook::react::ComponentName Name() {
    return SelectableTextName;
  }

  static facebook::react::ComponentHandle Handle() {
    return facebook::react::ComponentHandle(SelectableTextName);
  }

  static const SharedConcreteProps& defaultSharedProps();
  static UnsharedConcreteProps Props(const facebook::react::Props::Shared& baseProps);
  static UnsharedConcreteProps Props(
      const facebook::react::PropsParserContext& context,
      const facebook::react::RawProps& rawProps,
      const facebook::react::Props::Shared& baseProps);
};

using SelectableTextComponentDescriptor =
    facebook::react::BaseParagraphComponentDescriptor<SelectableTextShadowNode>;

inline bool isSelectableText(const facebook::react::ShadowView& view) {
  return view.componentHandle == SelectableTextShadowNode::Handle();
}

inline bool isText(const facebook::react::ShadowView& view) {
  return view.componentHandle == facebook::react::ParagraphShadowNode::Handle() ||
      isSelectableText(view);
}

} // namespace thinpane
