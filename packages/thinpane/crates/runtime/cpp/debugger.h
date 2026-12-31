#pragma once

#include <memory>

#include "rust/cxx.h"

namespace facebook::react::jsinspector_modern {
class HostTarget;
}

namespace thinpane {

class JsThread;
struct DebuggerEvents;
struct Sockets;

// Lets React Native DevTools debug the app, through Metro. It stays connected while the
// app starts again. Only debug builds can really be debugged.
class Debugger final {
 public:
  Debugger(
      rust::Box<DebuggerEvents> events,
      rust::Box<Sockets> sockets,
      rust::Str url,
      rust::Str appId,
      rust::Str appName);
  ~Debugger();

  // Goes on after a breakpoint.
  void resume() const;

  // The runtimes to debug register here, one after the other.
  facebook::react::jsinspector_modern::HostTarget& target() const;

  // Where everything about debugging happens. It goes on while JavaScript is stopped.
  JsThread& thread() const;

 private:
  struct State;
  std::unique_ptr<State> state_;
};

std::shared_ptr<Debugger> new_debugger(
    rust::Box<DebuggerEvents> events,
    rust::Box<Sockets> sockets,
    rust::Str url,
    rust::Str app_id,
    rust::Str app_name);

} // namespace thinpane
