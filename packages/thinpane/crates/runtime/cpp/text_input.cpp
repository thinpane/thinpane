#include "text_input.h"

#include <algorithm>
#include <utility>

#include <react/renderer/components/text/BaseParagraphComponentDescriptor.h>
#include <react/renderer/core/propsConversions.h>

#include "thinpane-runtime/src/bridge.rs.h"
#include "text_layouts.h"
#include "view_data.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

using State = TextInputShadowNode::ConcreteState;

// Text in the style of an input.
react::AttributedString inStyle(const react::TextAttributes& attributes, std::string text) {
  react::AttributedString string;
  string.setBaseTextAttributes(attributes);
  string.appendFragment(
      {.string = std::move(text), .textAttributes = attributes, .parentShadowView = {}});
  return string;
}

// Another text in the same styles, or in the base one if there's none for it.
react::AttributedString withText(
    const react::AttributedString& old,
    const react::TextAttributes& base,
    const std::string& text) {
  std::vector<rust::String> runs{rust::String()};
  for (const auto& fragment : old.getFragments()) {
    runs.push_back(rust::String::lossy(fragment.string));
  }
  const auto parts = change_runs({runs.data(), runs.size()}, text);
  auto string = inStyle(base, std::string(parts[0]));
  for (size_t index = 1; index < parts.size(); index++) {
    auto fragment = old.getFragments()[index - 1];
    fragment.string = std::string(parts[index]);
    string.appendFragment(std::move(fragment));
  }
  return string;
}

SubmitBehavior toSubmitBehavior(react::SubmitBehavior behavior) {
  switch (behavior) {
    case react::SubmitBehavior::Default:
    case react::SubmitBehavior::BlurAndSubmit:
      return SubmitBehavior::SubmitAndBlur;
    case react::SubmitBehavior::Submit:
      return SubmitBehavior::Submit;
    case react::SubmitBehavior::Newline:
      return SubmitBehavior::NewLine;
  }
}

} // namespace

const char TextInputName[] = "AndroidTextInput";

TextInputProps::TextInputProps(
    const react::PropsParserContext& context,
    const TextInputProps& sourceProps,
    const react::RawProps& rawProps)
    : BaseTextInputProps(context, sourceProps, rawProps),
      secureTextEntry(react::convertRawProp(
          context, rawProps, "secureTextEntry", sourceProps.secureTextEntry, false)),
      caretHidden(
          react::convertRawProp(context, rawProps, "caretHidden", sourceProps.caretHidden, false)),
      contextMenuHidden(react::convertRawProp(
          context, rawProps, "contextMenuHidden", sourceProps.contextMenuHidden, false)),
      selectTextOnFocus(react::convertRawProp(
          context, rawProps, "selectTextOnFocus", sourceProps.selectTextOnFocus, false)) {}

react::Size TextInputShadowNode::measureContent(
    const react::LayoutContext& context, const react::LayoutConstraints& constraints) const {
  const auto& props = getConcreteProps();
  const auto attributes = props.getEffectiveTextAttributes(context.fontSizeMultiplier);
  react::AttributedString string;
  string.setBaseTextAttributes(attributes);
  string.appendFragment(
      {.string = props.text, .textAttributes = attributes, .parentShadowView = {}});
  Attachments attachments;
  buildAttributedString(attributes, *this, string, attachments);

  // The state still has the app's last text, and what the user made of it. React Native's
  // own version would use that even if the app has a new one.
  const auto& state = getStateData();
  const auto& typed = state.attributedStringBox.getValue();
  if (const auto text = string.getString();
      text == state.reactTreeAttributedString.getString() && text != typed.getString()) {
    string = typed;
    // The user may want another size since it was typed.
    for (auto& fragment : string.getFragments()) {
      fragment.textAttributes.fontSizeMultiplier = context.fontSizeMultiplier;
    }
  }
  if (string.isEmpty()) {
    // Without any text, it's still as tall as a line.
    string = inStyle(attributes, props.placeholder.empty() ? " " : props.placeholder);
  }
  auto measurement = textLayoutManager_->measure(
      react::AttributedStringBox{std::move(string)},
      props.paragraphAttributes,
      {.pointScaleFactor = context.pointScaleFactor, .surfaceId = getSurfaceId()},
      getTextConstraints(constraints));
  return constraints.clamp(measurement.size);
}

TextInputComponentDescriptor::TextInputComponentDescriptor(
    const react::ComponentDescriptorParameters& parameters)
    : ConcreteComponentDescriptor(parameters),
      textLayoutManager_(
          react::getManagerByName<react::TextLayoutManager>(
              contextContainer_, react::TextLayoutManagerKey)) {}

void TextInputComponentDescriptor::adopt(react::ShadowNode& node) const {
  ConcreteComponentDescriptor::adopt(node);
  static_cast<TextInputShadowNode&>(node).setTextLayoutManager(textLayoutManager_);
}

TextInput toTextInput(const react::ShadowView& view) {
  const auto& props = textInputProps(view);
  const auto& state = static_cast<const State&>(*view.state).getData();
  auto attributes = props.getEffectiveTextAttributes(view.layoutMetrics.fontSizeMultiplier);
  attributes.layoutDirection = view.layoutMetrics.layoutDirection;
  const auto style = inStyle(attributes, " ");
  auto paragraph = toTextParagraph(style, props.paragraphAttributes);
  if (!props.multiline && !props.paragraphAttributes.textAlignVertical) {
    paragraph.vertical_alignment = TextAlignmentVertical::Center;
  }
  rust::Vec<TextRun> runs;
  for (const auto& fragment : state.reactTreeAttributedString.getFragments()) {
    runs.push_back(toTextRun(fragment));
  }
  rust::Vec<rust::String> pasteTypes;
  if (props.acceptPasteTypes) {
    for (const auto& type : *props.acceptPasteTypes) {
      pasteTypes.push_back(rust::String::lossy(type));
    }
  }
  auto toColor = [](const react::SharedColor& color) {
    return color ? static_cast<uint32_t>(*color) : 0;
  };
  return TextInput{
      .runs = std::move(runs),
      .measured_text = rust::String::lossy(state.attributedStringBox.getValue().getString()),
      .event_count = props.mostRecentEventCount,
      .area = toFrame(view.layoutMetrics.getContentFrame()),
      .scale = view.layoutMetrics.pointScaleFactor,
      .style = toTextRun(style.getFragments().front()),
      .paragraph = paragraph,
      .placeholder = rust::String::lossy(props.placeholder),
      .placeholder_color = toColor(props.placeholderTextColor),
      .cursor_color = toColor(props.cursorColor),
      .selection_color = toColor(props.selectionColor),
      .max_length = static_cast<size_t>(std::max(props.maxLength, 0)),
      .multiline = props.multiline,
      .secret = props.secureTextEntry && !props.multiline,
      .hides_cursor = props.caretHidden,
      .hides_menu = props.contextMenuHidden,
      .selects_on_focus = props.selectTextOnFocus,
      .submit_behavior = toSubmitBehavior(props.getNonDefaultSubmitBehavior()),
      .reports_pastes = props.acceptPasteTypes.has_value(),
      .paste_types = std::move(pasteTypes),
  };
}

void reportTextInput(const react::ShadowView& view, const TextInputEvent& event) {
  const std::string text(event.text);
  const auto& emitter = static_cast<const react::TextInputEventEmitter&>(*view.eventEmitter);
  const react::Size size = view.layoutMetrics.frame.size;
  const react::TextInputEventEmitter::Metrics metrics{
      .text = text,
      .selectionRange =
          {.location = event.selection_start, .length = event.selection_end - event.selection_start},
      .contentSize = {.width = event.content_width, .height = event.content_height},
      .contentOffset = {.x = event.scroll.x, .y = event.scroll.y},
      .contentInset = {},
      .containerSize = size,
      .eventCount = event.event_count,
      .layoutMeasurement = size,
      .zoomScale = 1,
      .target = view.tag,
  };
  switch (event.kind) {
    case TextInputEventKind::Measure:
    case TextInputEventKind::Change: {
      // It's measured with this from now on, before JavaScript knows of it.
      const auto base = textInputProps(view).getEffectiveTextAttributes(view.layoutMetrics.fontSizeMultiplier);
      static_cast<const State&>(*view.state)
          .updateState([base, text, eventCount = event.event_count](const State::Data& old) {
            auto data = std::make_shared<State::Data>(old);
            data->attributedStringBox = react::AttributedStringBox{
                withText(old.attributedStringBox.getValue(), base, text)};
            data->mostRecentEventCount = eventCount;
            return data;
          });
      if (event.kind == TextInputEventKind::Change) {
        emitter.onChange(metrics);
      }
      break;
    }
    case TextInputEventKind::Select:
      emitter.onSelectionChange(metrics);
      break;
    case TextInputEventKind::Resize:
      emitter.onContentSizeChange(metrics);
      break;
    case TextInputEventKind::Scroll:
      emitter.onScroll(metrics);
      break;
    case TextInputEventKind::Key:
      emitter.onKeyPress({.text = std::string(event.key), .eventCount = event.event_count});
      break;
    case TextInputEventKind::Submit:
      emitter.onSubmitEditing(metrics);
      break;
    case TextInputEventKind::EndEditing:
      emitter.onEndEditing(metrics);
      break;
  }
}

void reportPaste(const react::ShadowView& view, const Paste& paste) {
  // The types are the web's names.
  react::TextInputEventEmitter::PasteMetrics metrics{.target = view.tag};
  if (!paste.text.empty()) {
    metrics.types.emplace_back("text/plain");
    metrics.text = std::string(paste.text);
  }
  if (!paste.files.empty() || !paste.directories.empty()) {
    metrics.types.emplace_back("Files");
  }
  for (const auto& file : paste.files) {
    metrics.files.push_back({
        .blobId = std::string(file.blob_id),
        .size = static_cast<int64_t>(file.size),
        .type = std::string(file.kind),
        .name = std::string(file.name),
        .lastModified = file.last_modified,
        .uri = std::string(file.uri),
        .path = std::string(file.path),
    });
  }
  for (const auto& directory : paste.directories) {
    metrics.directories.push_back({
        .name = std::string(directory.name),
        .uri = std::string(directory.uri),
        .path = std::string(directory.path),
    });
  }
  static_cast<const react::TextInputEventEmitter&>(*view.eventEmitter).onPaste(metrics);
}

} // namespace thinpane
