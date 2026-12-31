#include "feature_flags.h"

#include <memory>

#include <react/featureflags/ReactNativeFeatureFlags.h>
#include <react/featureflags/ReactNativeFeatureFlagsOverridesOSSStable.h>

namespace thinpane {

namespace react = facebook::react;

namespace {

// What React Native turns on in its releases, and:
class FeatureFlags final : public react::ReactNativeFeatureFlagsOverridesOSSStable {
 public:
  // Report errors from C++ always, without a native module for JavaScript to
  // report them through.
  bool useAlwaysAvailableJSErrorHandling() override {
    return true;
  }

  // Without it, hovering works through events for react-native-windows.
  bool shouldPressibilityUseW3CPointerEventsForHover() override {
    return true;
  }

  // For `focus()` and `blur()` on views.
  bool enableImperativeFocus() override {
    return true;
  }
};

} // namespace

void setFeatureFlags() {
  static const bool done = [] {
    react::ReactNativeFeatureFlags::override(std::make_unique<FeatureFlags>());
    return true;
  }();
  (void)done;
}

} // namespace thinpane
