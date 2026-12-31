#pragma once

#include <memory>
#include <string>

#include <folly/dynamic.h>
#include <react/renderer/componentregistry/ComponentDescriptorProvider.h>
#include <react/renderer/components/view/ViewProps.h>
#include <react/renderer/mounting/ShadowTreeRegistry.h>
#include <react/renderer/mounting/ShadowView.h>

#include "elements.h"
#include "rust/cxx.h"

namespace thinpane {

struct AppComponents;
struct Element;
struct Events;

// The properties of a component the app has of its own.
class AppComponentProps final : public facebook::react::ViewProps {
 public:
  using facebook::react::ViewProps::ViewProps;

  // All of them, as JavaScript set them.
  folly::dynamic properties = folly::dynamic::object();
  // What the component made of them.
  std::shared_ptr<const rust::Box<Element>> element;
};

facebook::react::ComponentDescriptorProvider appComponentProvider(
    const std::string& name,
    std::shared_ptr<const rust::Box<AppComponents>> components,
    std::shared_ptr<const rust::Box<Events>> events);

// Null for other components.
inline const AppComponentProps* appComponentProps(const facebook::react::ShadowView& view) {
  return dynamic_cast<const AppComponentProps*>(view.props.get());
}

// Both have to exist for as long as the other is used.
std::unique_ptr<Elements> findElementsIn(const facebook::react::ShadowTreeRegistry& trees);

} // namespace thinpane
