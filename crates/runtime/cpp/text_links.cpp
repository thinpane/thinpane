#include "text_links.h"

#include <string>
#include <unordered_map>

#include <react/renderer/components/text/ParagraphShadowNode.h>
#include <react/renderer/components/text/TextShadowNode.h>
#include <react/renderer/components/view/accessibilityPropsConversions.h>

#include "thinpane-runtime/src/bridge.rs.h"

namespace thinpane {

namespace react = facebook::react;

namespace {

// Returns whether there's nothing left to find.
bool findNodesIn(
    const react::ShadowNode& node,
    std::unordered_set<react::Tag>& tags,
    const std::function<void(const react::ShadowNode&)>& found) {
  if (tags.erase(node.getTag()) > 0) {
    found(node);
  }
  if (tags.empty()) {
    return true;
  }
  for (const auto& child : node.getChildren()) {
    if (findNodesIn(*child, tags, found)) {
      return true;
    }
  }
  return false;
}

const react::AttributedString::Fragments& getFragments(const react::ShadowView& text) {
  using State = react::ParagraphShadowNode::ConcreteState;
  return static_cast<const State&>(*text.state).getData().attributedString.getFragments();
}

// The innermost link around each part of a text, by the part's tag. Parts only know
// whether there's one, but not which.
using LinksByPart = std::unordered_map<react::Tag, const react::TextShadowNode*>;

void collectLinks(
    const react::ShadowNode& parent, const react::TextShadowNode* link, LinksByPart& links) {
  for (const auto& child : parent.getChildren()) {
    const auto* text = dynamic_cast<const react::TextShadowNode*>(child.get());
    const auto* around = link;
    if (text != nullptr) {
      if (text->getConcreteProps().textAttributes.isPressable.value_or(false)) {
        around = text;
      }
      collectLinks(*text, around, links);
    }
    if (around != nullptr) {
      links.emplace(child->getTag(), around);
    }
  }
}

std::string roleOf(const react::TextShadowNode& link) {
  const auto& attributes = link.getConcreteProps().textAttributes;
  if (attributes.role) {
    return react::toString(*attributes.role);
  }
  return attributes.accessibilityRole ? react::toString(*attributes.accessibilityRole) : "link";
}

} // namespace

void findNodes(
    const react::ShadowNode& root,
    std::unordered_set<react::Tag> tags,
    const std::function<void(const react::ShadowNode&)>& found) {
  findNodesIn(root, tags, found);
}

bool hasLinks(const react::ShadowView& text) {
  for (const auto& fragment : getFragments(text)) {
    if (fragment.textAttributes.isPressable.value_or(false) &&
        fragment.parentShadowView.tag != text.tag) {
      return true;
    }
  }
  return false;
}

rust::Vec<TextLink> toLinks(const react::ShadowNode& text, const react::ShadowView& view) {
  LinksByPart parts;
  collectLinks(text, nullptr, parts);
  rust::Vec<TextLink> links;
  std::unordered_map<react::Tag, size_t> indexes;
  const auto& fragments = getFragments(view);
  for (size_t run = 0; run < fragments.size(); run++) {
    const auto& fragment = fragments[run];
    auto part = parts.find(fragment.parentShadowView.tag);
    if (part == parts.end()) {
      continue;
    }
    const auto& node = *part->second;
    auto [index, isNew] = indexes.emplace(node.getTag(), links.size());
    if (isNew) {
      links.push_back(
          TextLink{.tag = node.getTag(), .role = rust::String::lossy(roleOf(node)), .text = "", .runs = {}});
    }
    auto& link = links[index->second];
    link.runs.push_back(run);
    if (!fragment.isAttachment()) {
      link.text = rust::String::lossy(std::string(link.text) + fragment.string);
    }
  }
  return links;
}

} // namespace thinpane
