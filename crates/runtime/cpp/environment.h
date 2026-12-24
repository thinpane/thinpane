#pragma once

#include <memory>
#include <optional>

#include <ReactCommon/CallInvoker.h>
#include <ReactCommon/TurboModule.h>
#include <jsi/jsi.h>

#include "rust/cxx.h"

namespace host {

enum class ColorScheme : uint8_t;
struct Events;

// What JavaScript knows about the window and the desktop around it, besides the
// window's size. The state is only used on JavaScript's thread.
class Environment final : public std::enable_shared_from_this<Environment> {
 public:
  Environment(
      std::shared_ptr<facebook::react::CallInvoker> jsInvoker, ColorScheme systemColorScheme);

  // These can be called on any thread.
  void setVisible(bool isVisible);
  void setFocused(bool isFocused);
  void setSystemColorScheme(ColorScheme colorScheme);

  // The app's own choice, or none to follow the system.
  void chooseColorScheme(std::optional<ColorScheme> colorScheme);

  const char* appState() const;
  const char* colorScheme() const;

 private:
  void setColorScheme(ColorScheme system, std::optional<ColorScheme> chosen);

  std::shared_ptr<facebook::react::CallInvoker> jsInvoker_;
  bool isVisible_ = true;
  ColorScheme systemColorScheme_;
  std::optional<ColorScheme> chosenColorScheme_;
};

// The native modules behind `AppState`, `Appearance` and `Linking`.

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

} // namespace host
