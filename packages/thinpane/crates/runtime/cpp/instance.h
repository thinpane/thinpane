#pragma once

#include <cstdint>
#include <memory>

#include "rust/cxx.h"

namespace thinpane {

class Debugger;
enum class ScrollPhase : uint8_t;
struct AppComponents;
struct AppModules;
struct Blobs;
struct DragEvent;
struct Events;
struct KeyPress;
struct PointerEvent;
struct Offset;
struct Preferences;
struct SelectedRows;
struct WindowState;
struct Requests;
struct Script;
struct Sockets;
struct TextContext;
struct Paste;
struct TextInputEvent;
struct Touch;
struct Transaction;
struct WindowMetrics;

// A JavaScript runtime with React Native's scheduler, on its own thread. Only
// types Rust understands appear here; React Native's stay in the .cpp files.
class Instance {
 public:
  Instance(
      rust::Box<Events> events,
      rust::Box<Requests> requests,
      rust::Box<Sockets> sockets,
      rust::Box<Blobs> blobs,
      rust::Box<TextContext> textContext,
      const WindowMetrics& metrics,
      const Preferences& preferences,
      rust::Box<AppModules> modules,
      rust::Box<AppComponents> components,
      std::shared_ptr<Debugger> debugger);
  ~Instance();

  void load_script(rust::Box<Script> script, rust::Str url) const;
  void start_app(rust::Str name) const;
  void start_errors() const;
  void start_fast_refresh(rust::Str path, rust::Str host, uint16_t port) const;
  void open_window(int32_t window, const WindowMetrics& metrics) const;
  void close_window(int32_t window) const;
  void resize(int32_t window, const WindowMetrics& metrics) const;
  void set_visible(bool is_visible) const;
  void finish() const;
  void set_focused(bool is_focused) const;
  void set_preferences(const Preferences& preferences) const;
  void set_assisted(bool is_assisted) const;
  void set_window_state(int32_t window, const WindowState& state) const;
  void take_transaction(int32_t window, Transaction& transaction) const;
  rust::Vec<int32_t> reading_order(int32_t window) const;
  void touch(const Touch& touch) const;
  void pointer(const PointerEvent& event) const;
  int32_t scroll_blocker() const;
  void focus_changed(int32_t tag, bool is_focused) const;
  void copy_rows(int32_t list, const SelectedRows& rows, bool is_shared) const;
  void rows_unmounted(int32_t list, rust::Slice<const rust::String> ids) const;
  void press(int32_t tag) const;
  void request_close(int32_t tag) const;
  void activate(int32_t tag) const;
  void accessibility_action(int32_t tag, rust::Str name) const;
  void key(int32_t tag, const KeyPress& key) const;
  void shortcut(int32_t id) const;
  void window_focused(int32_t window) const;
  void ask_to_close(int32_t window) const;
  void text_input(int32_t tag, const TextInputEvent& event) const;
  void pasted(int32_t tag, const Paste& paste) const;
  void drag(const DragEvent& event) const;
  void scrolled(int32_t tag, Offset offset) const;
  void scroll_phase(int32_t tag, ScrollPhase phase, Offset offset) const;
  void scroll_let_go(int32_t tag, Offset offset, Offset velocity, Offset target) const;
  void pulled(int32_t tag, float distance, bool is_over) const;
  void image_loading(int32_t tag) const;
  void image_progressed(int32_t tag, uint64_t loaded, uint64_t total) const;
  void image_loaded(int32_t tag, rust::Str uri, uint32_t width, uint32_t height) const;
  void image_failed(int32_t tag, rust::Str reason, uint16_t status) const;
  void start_frame() const;
  void run_animations() const;

 private:
  void interrupt() const;

  struct State;
  std::unique_ptr<State> state_;
};

std::unique_ptr<Instance> new_instance(
    rust::Box<Events> events,
    rust::Box<Requests> requests,
    rust::Box<Sockets> sockets,
    rust::Box<Blobs> blobs,
    rust::Box<TextContext> text_context,
    const WindowMetrics& metrics,
    const Preferences& preferences,
    rust::Box<AppModules> modules,
    rust::Box<AppComponents> components,
    std::shared_ptr<Debugger> debugger);

} // namespace thinpane
