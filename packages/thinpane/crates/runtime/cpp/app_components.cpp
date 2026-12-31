#include "app_components.h"

#include <utility>

#include <react/renderer/components/view/ConcreteViewShadowNode.h>
#include <react/renderer/core/ConcreteComponentDescriptor.h>
#include <react/renderer/graphics/PlatformColorParser.h>

#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

namespace react = facebook::react;
namespace yoga = facebook::yoga;

namespace {

void add(const folly::dynamic& value, rust::Vec<Token>& tokens);

void addObject(const folly::dynamic& object, rust::Vec<Token>& tokens) {
  tokens.push_back({.kind = TokenKind::Object, .length = object.size()});
  for (const auto& [name, property] : object.items()) {
    tokens.push_back({.kind = TokenKind::Text, .text = toRust(name.getString())});
    add(property, tokens);
  }
}

void add(const folly::dynamic& value, rust::Vec<Token>& tokens) {
  if (value.isNull()) {
    tokens.push_back({.kind = TokenKind::Null});
  } else if (value.isBool()) {
    tokens.push_back({.kind = TokenKind::Boolean, .number = value.getBool() ? 1.0 : 0.0});
  } else if (value.isNumber()) {
    tokens.push_back({.kind = TokenKind::Number, .number = value.asDouble()});
  } else if (value.isString()) {
    tokens.push_back({.kind = TokenKind::Text, .text = toRust(value.getString())});
  } else if (value.isArray()) {
    tokens.push_back({.kind = TokenKind::Array, .length = value.size()});
    for (const auto& item : value) {
      add(item, tokens);
    }
  } else if (const auto* system = value.get_ptr("system"); system && system->isString()) {
    // One of the system's colors, which are numbers like any other here.
    const auto color = static_cast<int32_t>(react::toSystemColor(system->getString()));
    tokens.push_back(
        {.kind = TokenKind::Number, .number = static_cast<double>(static_cast<uint32_t>(color))});
  } else {
    addObject(value, tokens);
  }
}

// Covers its parent, without a say in the layout.
yoga::Style coveringStyle() {
  yoga::Style style;
  style.setPositionType(yoga::PositionType::Absolute);
  style.setPosition(yoga::Edge::All, yoga::Style::Length::points(0));
  return style;
}

// Only stands for the others. Each has its own name.
constexpr char AppComponentName[] = "AppComponent";

using AppComponentShadowNode =
    react::ConcreteViewShadowNode<AppComponentName, AppComponentProps>;

// What a descriptor has to know of its component.
struct AppComponent {
  std::string name;
  bool isNested;
  std::shared_ptr<const rust::Box<AppComponents>> components;
  std::shared_ptr<const rust::Box<Events>> events;
};

class AppComponentDescriptor final
    : public react::ConcreteComponentDescriptor<AppComponentShadowNode> {
 public:
  using ConcreteComponentDescriptor::ConcreteComponentDescriptor;

  react::ComponentHandle getComponentHandle() const override {
    return reinterpret_cast<react::ComponentHandle>(getComponentName());
  }

  react::ComponentName getComponentName() const override {
    return component().name.c_str();
  }

  react::Props::Shared cloneProps(
      const react::PropsParserContext& context,
      const react::Props::Shared& oldProps,
      react::RawProps rawProps) const override {
    const auto changes = rawProps.toDynamic();
    rawProps.parse(rawPropsParser_);
    const auto& old = static_cast<const AppComponentProps&>(
        oldProps ? *oldProps : *AppComponentShadowNode::defaultSharedProps());
    auto props = std::make_shared<AppComponentProps>(context, old, rawProps);
    props->properties = old.properties;
    for (const auto& [name, value] : changes.items()) {
      // React sends null for those that are gone.
      if (value.isNull()) {
        props->properties.erase(name);
      } else {
        props->properties[name] = value;
      }
    }
    if (component().isNested) {
      props->yogaStyle = coveringStyle();
    }
    rust::Vec<Token> tokens;
    addObject(props->properties, tokens);
    props->element = std::make_shared<const rust::Box<Element>>(
        (*component().components)->make(component().name, std::move(tokens)));
    if (const auto problem = (*props->element)->problem(); !problem.empty()) {
      constexpr uint32_t kErrorLevel = 3;
      (*component().events)->log(kErrorLevel, std::string(problem));
    }
    return props;
  }

 private:
  const AppComponent& component() const {
    return *static_cast<const AppComponent*>(flavor_.get());
  }
};

const AppComponentProps* appComponentProps(const react::ShadowNode& node) {
  return dynamic_cast<const AppComponentProps*>(node.getProps().get());
}

void add(const react::ShadowNode& node, FoundView& found) {
  const auto* props = appComponentProps(node);
  // It can't have any others in it that matter.
  if (!props || !props->element) {
    return;
  }
  found.start(node.getTag(), **props->element);
  for (const auto& child : node.getChildren()) {
    add(*child, found);
  }
  found.end();
}

// `around` is the outermost view of a component that the node is in, if any.
const react::ShadowNode* findView(
    const react::ShadowNode& node, react::Tag tag, const react::ShadowNode* around) {
  if (!around && appComponentProps(node)) {
    around = &node;
  }
  if (node.getTag() == tag) {
    return around;
  }
  for (const auto& child : node.getChildren()) {
    if (const auto* view = findView(*child, tag, around)) {
      return view;
    }
  }
  return nullptr;
}

class ElementsIn final : public Elements {
 public:
  explicit ElementsIn(const react::ShadowTreeRegistry& trees) : trees_(trees) {}

  void find(int32_t tag, FoundView& found) const override {
    trees_.enumerate([&](const react::ShadowTree& tree, bool& stop) {
      const auto root = tree.getCurrentRevision().rootShadowNode;
      const auto* view = findView(*root, tag, nullptr);
      if (!view) {
        return;
      }
      stop = true;
      const auto& size =
          static_cast<const react::LayoutableShadowNode&>(*view).getLayoutMetrics().frame.size;
      found.set_size(size.width, size.height);
      add(*view, found);
    });
  }

 private:
  const react::ShadowTreeRegistry& trees_;
};

} // namespace

std::unique_ptr<Elements> findElementsIn(const react::ShadowTreeRegistry& trees) {
  return std::make_unique<ElementsIn>(trees);
}

react::ComponentDescriptorProvider appComponentProvider(
    const std::string& name,
    std::shared_ptr<const rust::Box<AppComponents>> components,
    std::shared_ptr<const rust::Box<Events>> events) {
  const auto isNested = (*components)->is_nested(name);
  // The handle and the name point into it, and the provider keeps it.
  auto component = std::make_shared<const AppComponent>(AppComponent{
      .name = name,
      .isNested = isNested,
      .components = std::move(components),
      .events = std::move(events)});
  return {
      .handle = reinterpret_cast<react::ComponentHandle>(component->name.c_str()),
      .name = component->name.c_str(),
      .flavor = component,
      .constructor = react::concreteComponentDescriptorConstructor<AppComponentDescriptor>,
  };
}

} // namespace thinpane
