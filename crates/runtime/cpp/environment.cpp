#include "environment.h"

#include <map>
#include <string>
#include <utility>

#include <FBReactNativeSpec/FBReactNativeSpecJSI.h>
#include <react/bridging/Bridging.h>

#include "device_events.h"
#include "js_strings.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "settler.h"
#include "window.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

namespace {

using OnState = react::AsyncCallback<bool>;
using OnError = react::AsyncCallback<jsi::Object>;

jsi::Object toObject(
    jsi::Runtime& runtime, bool isMaximized, bool isFullScreen, uint32_t titleBarInset) {
  jsi::Object insets(runtime);
  insets.setProperty(runtime, "left", static_cast<double>(titleBarInset));
  insets.setProperty(runtime, "right", 0);
  jsi::Object state(runtime);
  state.setProperty(runtime, "isMaximized", isMaximized);
  state.setProperty(runtime, "isFullScreen", isFullScreen);
  state.setProperty(runtime, "titleBarInsets", std::move(insets));
  return state;
}

// iOS's, which `AccessibilityInfo` uses anywhere but on Android.
class AccessibilityManager final
    : public react::NativeAccessibilityManagerCxxSpec<AccessibilityManager> {
 public:
  AccessibilityManager(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events,
      std::shared_ptr<const Environment> environment)
      : NativeAccessibilityManagerCxxSpec(std::move(jsInvoker)),
        events_(std::move(events)),
        environment_(std::move(environment)) {}

  void getCurrentVoiceOverState(
      jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(environment_->isAssisted());
  }

  void getCurrentReduceMotionState(
      jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(environment_->hasReducedMotion());
  }

  // What iOS calls more contrast.
  void getCurrentDarkerSystemColorsState(
      jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(environment_->hasHighContrast());
  }

  // Desktops don't have these, or don't tell.
  void getCurrentBoldTextState(jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }
  void getCurrentGrayscaleState(jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }
  void getCurrentInvertColorsState(jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }
  void getCurrentPrefersCrossFadeTransitionsState(
      jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }
  void getCurrentShowBordersState(jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }
  void getCurrentReduceTransparencyState(
      jsi::Runtime&, const OnState& onState, const OnError&) {
    onState(false);
  }

  void announceForAccessibility(jsi::Runtime&, const std::string& text) {
    (*events_)->announcement_requested(toRust(text), false);
  }

  void announceForAccessibilityWithOptions(
      jsi::Runtime& runtime, const std::string& text, jsi::Object options) {
    auto queue = options.getProperty(runtime, "queue");
    auto waits = queue.isBool() && queue.getBool();
    auto isUrgent = !waits && getString(runtime, options, "priority") == "high";
    (*events_)->announcement_requested(toRust(text), isUrgent);
  }

  // Nothing in React Native calls these here.
  void setAccessibilityContentSizeMultipliers(jsi::Runtime&, jsi::Object) {}
  void setAccessibilityFocus(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
  std::shared_ptr<const Environment> environment_;
};

class AppState final : public react::NativeAppStateCxxSpec<AppState> {
 public:
  AppState(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const Environment> environment)
      : NativeAppStateCxxSpec(std::move(jsInvoker)), environment_(std::move(environment)) {}

  jsi::Object getConstants(jsi::Runtime& runtime) {
    jsi::Object constants(runtime);
    constants.setProperty(runtime, "initialAppState", environment_->appState());
    return constants;
  }

  void getCurrentAppState(
      jsi::Runtime&,
      const react::AsyncCallback<std::map<std::string, std::string>>& onState,
      const react::AsyncCallback<>&) {
    onState({{"app_state", environment_->appState()}});
  }

  // Events are sent whether or not anything listens. It's the same below.
  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const Environment> environment_;
};

class Appearance final : public react::NativeAppearanceCxxSpec<Appearance> {
 public:
  Appearance(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events,
      std::shared_ptr<Environment> environment)
      : NativeAppearanceCxxSpec(std::move(jsInvoker)),
        events_(std::move(events)),
        environment_(std::move(environment)) {}

  std::string getColorScheme(jsi::Runtime&) {
    return environment_->colorScheme();
  }

  void setColorScheme(jsi::Runtime&, const std::string& name) {
    auto isDark = name == "dark";
    auto isChosen = isDark || name == "light";
    auto colorScheme = isDark ? ColorScheme::Dark : ColorScheme::Light;
    environment_->chooseColorScheme(isChosen ? std::optional(colorScheme) : std::nullopt);
    (*events_)->color_scheme_chosen(isChosen, colorScheme);
  }

  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
  std::shared_ptr<Environment> environment_;
};

class Linking final : public react::NativeLinkingManagerCxxSpec<Linking> {
 public:
  Linking(
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<Events>> events)
      : NativeLinkingManagerCxxSpec(std::move(jsInvoker)), events_(std::move(events)) {}

  // Links can't open the app yet.
  react::AsyncPromise<std::optional<std::string>> getInitialURL(jsi::Runtime& runtime) {
    react::AsyncPromise<std::optional<std::string>> promise(runtime, jsInvoker_);
    promise.resolve(std::nullopt);
    return promise;
  }

  react::AsyncPromise<bool> canOpenURL(jsi::Runtime& runtime, const std::string& url) {
    react::AsyncPromise<bool> promise(runtime, jsInvoker_);
    (*events_)->link_check_requested(
        toRust(url), std::make_unique<BooleanSettler>(Settler(jsInvoker_, promise)));
    return promise;
  }

  react::AsyncPromise<bool> openURL(jsi::Runtime& runtime, const std::string& url) {
    react::AsyncPromise<bool> promise(runtime, jsInvoker_);
    (*events_)->link_open_requested(
        toRust(url), std::make_unique<BooleanSettler>(Settler(jsInvoker_, promise)));
    return promise;
  }

  react::AsyncPromise<bool> openSettings(jsi::Runtime& runtime) {
    react::AsyncPromise<bool> promise(runtime, jsInvoker_);
    promise.reject(react::Error("Desktops have no settings for each app to open."));
    return promise;
  }

  void addListener(jsi::Runtime&, const std::string&) {}
  void removeListeners(jsi::Runtime&, double) {}

 private:
  std::shared_ptr<const rust::Box<Events>> events_;
};

} // namespace

Environment::Environment(
    std::shared_ptr<react::CallInvoker> jsInvoker, const Preferences& preferences)
    : jsInvoker_(std::move(jsInvoker)),
      hasReducedMotion_(preferences.reduced_motion),
      hasHighContrast_(preferences.high_contrast),
      systemColorScheme_(preferences.color_scheme) {}

void Environment::setVisible(bool isVisible) {
  jsInvoker_->invokeAsync([self = shared_from_this(), isVisible](jsi::Runtime& runtime) {
    if (isVisible == self->isVisible_) {
      return;
    }
    self->isVisible_ = isVisible;
    jsi::Object state(runtime);
    state.setProperty(runtime, "app_state", self->appState());
    emitDeviceEvent(runtime, "appStateDidChange", std::move(state));
  });
}

void Environment::setFocused(bool isFocused) {
  jsInvoker_->invokeAsync([isFocused](jsi::Runtime& runtime) {
    emitDeviceEvent(runtime, "appStateFocusChange", isFocused);
  });
}

void Environment::setPreferences(const Preferences& preferences) {
  jsInvoker_->invokeAsync([self = shared_from_this(), colorScheme = preferences.color_scheme] {
    self->setColorScheme(colorScheme, self->chosenColorScheme_);
  });
  set(&Environment::hasReducedMotion_, preferences.reduced_motion, "reduceMotionChanged");
  set(&Environment::hasHighContrast_, preferences.high_contrast, "darkerSystemColorsChanged");
}

void Environment::setAssisted(bool isAssisted) {
  set(&Environment::isAssisted_, isAssisted, "screenReaderChanged");
}

void Environment::setWindowState(int32_t window, const WindowState& state) {
  jsInvoker_->invokeAsync([self = shared_from_this(), window, state](jsi::Runtime& runtime) {
    if (window == kMainWindow) {
      self->isMaximized_ = state.is_maximized;
      self->isFullScreen_ = state.is_full_screen;
      self->titleBarInset_ = state.title_bar_inset;
    }
    auto event =
        toObject(runtime, state.is_maximized, state.is_full_screen, state.title_bar_inset);
    event.setProperty(runtime, "window", window);
    emitDeviceEvent(runtime, "windowStateChanged", std::move(event));
  });
}

void Environment::set(bool Environment::* value, bool to, const char* event) {
  jsInvoker_->invokeAsync([self = shared_from_this(), value, to, event](jsi::Runtime& runtime) {
    if (std::exchange((*self).*value, to) != to) {
      emitDeviceEvent(runtime, event, to);
    }
  });
}

void Environment::chooseColorScheme(std::optional<ColorScheme> colorScheme) {
  setColorScheme(systemColorScheme_, colorScheme);
}

void Environment::setColorScheme(ColorScheme system, std::optional<ColorScheme> chosen) {
  auto before = chosenColorScheme_.value_or(systemColorScheme_);
  systemColorScheme_ = system;
  chosenColorScheme_ = chosen;
  if (chosen.value_or(system) == before) {
    return;
  }
  // `Appearance` in JavaScript only knows its own choice once this has returned.
  jsInvoker_->invokeAsync([self = shared_from_this()](jsi::Runtime& runtime) {
    jsi::Object appearance(runtime);
    appearance.setProperty(runtime, "colorScheme", self->colorScheme());
    emitDeviceEvent(runtime, "appearanceChanged", std::move(appearance));
  });
}

const char* Environment::appState() const {
  return isVisible_ ? "active" : "background";
}

const char* Environment::colorScheme() const {
  return chosenColorScheme_.value_or(systemColorScheme_) == ColorScheme::Dark ? "dark" : "light";
}

bool Environment::isAssisted() const {
  return isAssisted_;
}

bool Environment::hasReducedMotion() const {
  return hasReducedMotion_;
}

bool Environment::hasHighContrast() const {
  return hasHighContrast_;
}

jsi::Object Environment::windowState(jsi::Runtime& runtime) const {
  return toObject(runtime, isMaximized_, isFullScreen_, titleBarInset_);
}

std::shared_ptr<react::TurboModule> makeAccessibilityManager(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const Environment> environment) {
  return std::make_shared<AccessibilityManager>(
      std::move(jsInvoker), std::move(events), std::move(environment));
}

std::shared_ptr<react::TurboModule> makeAppState(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const Environment> environment) {
  return std::make_shared<AppState>(std::move(jsInvoker), std::move(environment));
}

std::shared_ptr<react::TurboModule> makeAppearance(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<Environment> environment) {
  return std::make_shared<Appearance>(
      std::move(jsInvoker), std::move(events), std::move(environment));
}

std::shared_ptr<react::TurboModule> makeLinking(
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events) {
  return std::make_shared<Linking>(std::move(jsInvoker), std::move(events));
}

} // namespace thinpane
