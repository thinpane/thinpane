#pragma once

#include <memory>
#include <optional>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>
#include <jsi/jsi.h>

#include "rust/cxx.h"

namespace thinpane {

enum class ColorScheme : uint8_t;
struct Events;
struct Preferences;
struct WindowState;

// What JavaScript knows about the windows and the desktop around them, besides their
// size. The state is only used on JavaScript's thread.
class Environment final : public std::enable_shared_from_this<Environment> {
 public:
  Environment(
      std::shared_ptr<facebook::react::CallInvoker> jsInvoker, const Preferences& preferences);

  // These can be called on any thread.
  void setVisible(bool isVisible);
  void setFocused(bool isFocused);
  void setPreferences(const Preferences& preferences);
  void setAssisted(bool isAssisted);
  void setWindowState(int32_t window, const WindowState& state);

  // The app's own choice, or none to follow the system.
  void chooseColorScheme(std::optional<ColorScheme> colorScheme);

  const char* appState() const;
  const char* colorScheme() const;
  bool isAssisted() const;
  bool hasReducedMotion() const;
  bool hasHighContrast() const;
  // The main window's. JavaScript is there before any other opens, and hears of those.
  facebook::jsi::Object windowState(facebook::jsi::Runtime& runtime) const;

 private:
  void setColorScheme(ColorScheme system, std::optional<ColorScheme> chosen);

  std::shared_ptr<facebook::react::CallInvoker> jsInvoker_;
  // Changes one of the values below, and tells JavaScript.
  void set(bool Environment::* value, bool to, const char* event);

  bool isVisible_ = true;
  bool isAssisted_ = false;
  // The main window.
  bool isMaximized_ = false;
  bool isFullScreen_ = false;
  uint32_t titleBarInset_ = 0;
  bool hasReducedMotion_;
  bool hasHighContrast_;
  ColorScheme systemColorScheme_;
  std::optional<ColorScheme> chosenColorScheme_;
};

// The native modules behind `AccessibilityInfo`, `AppState`, `Appearance` and `Linking`.

std::shared_ptr<facebook::react::TurboModule> makeAccessibilityManager(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<const Environment> environment);

std::shared_ptr<facebook::react::TurboModule> makeAppState(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const Environment> environment);

std::shared_ptr<facebook::react::TurboModule> makeAppearance(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events,
    std::shared_ptr<Environment> environment);

std::shared_ptr<facebook::react::TurboModule> makeLinking(
    std::shared_ptr<facebook::react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<Events>> events);

} // namespace thinpane
