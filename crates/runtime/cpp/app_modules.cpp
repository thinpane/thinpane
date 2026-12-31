#include "app_modules.h"

#include <utility>
#include <vector>

#include <jsi/jsi.h>
#include <react/bridging/Bridging.h>
#include <react/bridging/EventEmitter.h>

#include "js_strings.h"
#include "js_thread.h"
#include "promises.h"
#include "thinpane-runtime/src/bridge.rs.h"
#include "settler.h"

namespace thinpane {

namespace jsi = facebook::jsi;
namespace react = facebook::react;

// A value for JavaScript's thread from another.
struct Sent {
  std::shared_ptr<const rust::Vec<Token>> tokens;
};

namespace {

// Objects can contain themselves.
constexpr int kMaxDepth = 100;

// JavaScript can change them later.
rust::Vec<uint8_t> copyBytes(
    jsi::Runtime& runtime, const jsi::ArrayBuffer& buffer, size_t offset, size_t size) {
  return copy_bytes({buffer.data(runtime) + offset, size});
}

void add(jsi::Runtime& runtime, const jsi::Value& value, rust::Vec<Token>& tokens, int depth) {
  if (depth > kMaxDepth) {
    throw jsi::JSError(runtime, "Native modules can't take values with that many levels");
  }
  if (value.isUndefined() || value.isNull()) {
    tokens.push_back({.kind = TokenKind::Null});
  } else if (value.isBool()) {
    tokens.push_back({.kind = TokenKind::Boolean, .number = value.getBool() ? 1.0 : 0.0});
  } else if (value.isNumber()) {
    tokens.push_back({.kind = TokenKind::Number, .number = value.getNumber()});
  } else if (value.isString()) {
    tokens.push_back(
        {.kind = TokenKind::Text, .text = toRust(value.getString(runtime).utf8(runtime))});
  } else if (!value.isObject() || value.getObject(runtime).isFunction(runtime)) {
    throw jsi::JSError(runtime, "Native modules can't take functions, symbols or `BigInt`s");
  } else if (auto object = value.getObject(runtime); object.isArray(runtime)) {
    const auto array = object.getArray(runtime);
    const auto size = array.size(runtime);
    tokens.push_back({.kind = TokenKind::Array, .length = size});
    for (size_t index = 0; index < size; index++) {
      add(runtime, array.getValueAtIndex(runtime, index), tokens, depth + 1);
    }
  } else if (object.isArrayBuffer(runtime)) {
    const auto buffer = object.getArrayBuffer(runtime);
    tokens.push_back(
        {.kind = TokenKind::Bytes, .bytes = copyBytes(runtime, buffer, 0, buffer.size(runtime))});
  } else if (object.isTypedArray(runtime)) {
    auto array = object.getTypedArray(runtime);
    tokens.push_back(
        {.kind = TokenKind::Bytes,
         .bytes = copyBytes(
             runtime,
             array.buffer(runtime),
             array.byteOffset(runtime),
             array.byteLength(runtime))});
  } else {
    const auto names = object.getPropertyNames(runtime);
    const auto size = names.size(runtime);
    tokens.push_back({.kind = TokenKind::Object, .length = size});
    for (size_t index = 0; index < size; index++) {
      const auto name = names.getValueAtIndex(runtime, index).toString(runtime);
      tokens.push_back({.kind = TokenKind::Text, .text = toRust(name.utf8(runtime))});
      add(runtime, object.getProperty(runtime, name), tokens, depth + 1);
    }
  }
}

rust::Vec<Token> toTokens(jsi::Runtime& runtime, const jsi::Value* arguments, size_t count) {
  rust::Vec<Token> tokens;
  for (size_t index = 0; index < count; index++) {
    add(runtime, arguments[index], tokens, 0);
  }
  return tokens;
}

// Moves on to the token after the value.
jsi::Value takeValue(jsi::Runtime& runtime, rust::Vec<Token>::const_iterator& next) {
  const auto& token = *next++;
  switch (token.kind) {
    case TokenKind::Null:
      return jsi::Value::null();
    case TokenKind::Boolean:
      return token.number != 0;
    case TokenKind::Number:
      return token.number;
    case TokenKind::Text:
      return toJs(runtime, token.text);
    case TokenKind::Bytes: {
      // Each listener of an event can change its own.
      std::vector<uint8_t> bytes(token.bytes.begin(), token.bytes.end());
      return jsi::ArrayBuffer(
          runtime, react::AsyncArrayBuffer::wrap(std::move(bytes)).getMutableBuffer());
    }
    case TokenKind::Array: {
      jsi::Array array(runtime, token.length);
      for (size_t index = 0; index < token.length; index++) {
        array.setValueAtIndex(runtime, index, takeValue(runtime, next));
      }
      return array;
    }
    case TokenKind::Object: {
      jsi::Object object(runtime);
      for (size_t index = 0; index < token.length; index++) {
        const auto name = toJs(runtime, (next++)->text);
        object.setProperty(runtime, name, takeValue(runtime, next));
      }
      return object;
    }
  }
}

} // namespace
} // namespace thinpane

template <>
struct facebook::react::Bridging<thinpane::Sent> {
  static jsi::Value toJs(jsi::Runtime& runtime, const thinpane::Sent& returned) {
    auto next = returned.tokens->begin();
    return thinpane::takeValue(runtime, next);
  }
};

namespace thinpane {
namespace {

using Emitter = react::AsyncEventEmitter<Sent>;

class EmitterListeners final : public EventListeners {
 public:
  explicit EmitterListeners(std::shared_ptr<Emitter> emitter) : emitter_(std::move(emitter)) {}

  void send(rust::Vec<Token> value) const override {
    emitter_->emit(Sent{std::make_shared<const rust::Vec<Token>>(std::move(value))});
  }

 private:
  std::shared_ptr<Emitter> emitter_;
};

class ValueSettler final : public ValuePromise {
 public:
  ValueSettler(Settler<Sent> settler, std::weak_ptr<JsThread> thread)
      : settler_(std::move(settler)), work_(std::move(thread)) {}

  void resolve(rust::Vec<Token> value) override {
    settler_.resolve({std::make_shared<const rust::Vec<Token>>(std::move(value))});
  }

  void reject(rust::Str reason) override {
    settler_.reject(reason);
  }

 private:
  Settler<Sent> settler_;
  Work work_;
};

class AppModule final : public react::TurboModule {
 public:
  AppModule(
      const std::string& name,
      std::shared_ptr<react::CallInvoker> jsInvoker,
      std::shared_ptr<const rust::Box<AppModules>> modules,
      std::weak_ptr<JsThread> thread)
      : TurboModule(name, std::move(jsInvoker)),
        functions_((*modules)->functions(name)),
        modules_(std::move(modules)),
        thread_(std::move(thread)) {
    for (const auto& event : (*modules_)->events(name_)) {
      auto emitter = std::make_shared<Emitter>();
      eventEmitterMap_.emplace(std::string(event), emitter);
      (*modules_)->connect(name_, event, std::make_unique<EmitterListeners>(std::move(emitter)));
    }
  }

  std::vector<jsi::PropNameID> getPropertyNames(jsi::Runtime& runtime) override {
    std::vector<jsi::PropNameID> names;
    for (const auto& function : functions_) {
      names.push_back(jsi::PropNameID::forUtf8(runtime, std::string(function.name)));
    }
    for (const auto& [name, _] : eventEmitterMap_) {
      names.push_back(jsi::PropNameID::forUtf8(runtime, name));
    }
    return names;
  }

 protected:
  jsi::Value create(jsi::Runtime& runtime, const jsi::PropNameID& property) override {
    const auto name = property.utf8(runtime);
    for (const auto& function : functions_) {
      if (function.name == name) {
        return jsi::Function::createFromHostFunction(
            runtime,
            property,
            0,
            [this, name, isTask = function.is_task](
                jsi::Runtime& runtime,
                const jsi::Value&,
                const jsi::Value* arguments,
                size_t count) {
              auto tokens = toTokens(runtime, arguments, count);
              return isTask ? start(runtime, name, std::move(tokens))
                            : call(runtime, name, std::move(tokens));
            });
      }
    }
    // Events are React Native's.
    return TurboModule::create(runtime, property);
  }

 private:
  jsi::Value call(jsi::Runtime& runtime, const std::string& function, rust::Vec<Token> arguments) {
    try {
      const auto returned = (*modules_)->call(name_, function, std::move(arguments));
      auto next = returned.begin();
      return takeValue(runtime, next);
    } catch (const rust::Error& error) {
      throw jsi::JSError(runtime, error.what());
    }
  }

  jsi::Value start(jsi::Runtime& runtime, const std::string& function, rust::Vec<Token> arguments) {
    react::AsyncPromise<Sent> promise(runtime, jsInvoker_);
    (*modules_)->start(
        name_,
        function,
        std::move(arguments),
        std::make_unique<ValueSettler>(Settler(jsInvoker_, promise), thread_));
    return promise.get(runtime);
  }

  rust::Vec<ModuleFunction> functions_;
  std::shared_ptr<const rust::Box<AppModules>> modules_;
  std::weak_ptr<JsThread> thread_;
};

} // namespace

std::shared_ptr<react::TurboModule> makeAppModule(
    const std::string& name,
    std::shared_ptr<react::CallInvoker> jsInvoker,
    std::shared_ptr<const rust::Box<AppModules>> modules,
    std::weak_ptr<JsThread> thread) {
  return std::make_shared<AppModule>(
      name, std::move(jsInvoker), std::move(modules), std::move(thread));
}

} // namespace thinpane
