#include "selectable_text.h"

#include <react/renderer/core/propsConversions.h>

namespace thinpane {

namespace react = facebook::react;

const char SelectableTextName[] = "SelectableParagraph";

SelectableTextProps::SelectableTextProps(
    const react::PropsParserContext& context,
    const SelectableTextProps& sourceProps,
    const react::RawProps& rawProps)
    : BaseParagraphProps(context, sourceProps, rawProps),
      selectionColor(react::convertRawProp(
          context, rawProps, "selectionColor", sourceProps.selectionColor, {})) {}

const SelectableTextShadowNode::SharedConcreteProps&
SelectableTextShadowNode::defaultSharedProps() {
  static const SharedConcreteProps props = std::make_shared<const SelectableTextProps>();
  return props;
}

SelectableTextShadowNode::UnsharedConcreteProps SelectableTextShadowNode::Props(
    const react::Props::Shared& baseProps) {
  const auto& base = baseProps ? baseProps : defaultSharedProps();
  return std::make_shared<SelectableTextProps>(static_cast<const SelectableTextProps&>(*base));
}

SelectableTextShadowNode::UnsharedConcreteProps SelectableTextShadowNode::Props(
    const react::PropsParserContext& context,
    const react::RawProps& rawProps,
    const react::Props::Shared& baseProps) {
  const auto& base = baseProps ? baseProps : defaultSharedProps();
  return std::make_shared<SelectableTextProps>(
      context, static_cast<const SelectableTextProps&>(*base), rawProps);
}

} // namespace thinpane
