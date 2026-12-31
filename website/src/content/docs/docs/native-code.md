---
title: Native code
description: Write functions, events and components for JavaScript in Rust.
---

Native code for Thinpane is written in Rust. It's a part of your app, so there's nothing to
generate or link.

## Functions

A module is a name with functions. This one tells JavaScript what system it's on, and reads
files:

```rust title="src/main.rs"
use thinpane::native::{Module, Native};

fn system() -> Module {
    Module::new("System")
        .function("name", || Ok(env::consts::OS))
        .task("read", |path: String| Ok(fs::read_to_string(path)?))
}

fn native() -> Native {
    Native {
        modules: vec![system()],
        ..Native::default()
    }
}
```

Add it to the app, in `main`:

```rust
native: &[native],
```

JavaScript finds it by its name:

```tsx title="App.tsx"
import {useEffect, useState} from 'react';
import {Text, TurboModuleRegistry, type TurboModule} from 'react-native';

interface System extends TurboModule {
  /** Like `linux`, `windows` or `macos`. */
  name(): string;
  read(path: string): Promise<string>;
}

const System = TurboModuleRegistry.getEnforcing<System>('System');

export default function App() {
  const [text, setText] = useState('');
  useEffect(() => {
    System.read('package.json')
      .then(setText)
      .catch(error => setText(error.message));
  }, []);
  return (
    <Text>
      {System.name()}
      {'\n'}
      {text}
    </Text>
  );
}
```

- Any name works for a module, except those that start with `Thinpane`. One of React Native's, like
  `Appearance`, takes the place of that module.
- JavaScript waits for a `function`, so it has to be quick.
- A `task` runs on another thread, and JavaScript gets a promise.
- They take up to six arguments, of any type that `serde` can deserialize, and return any that it
  can serialize. What JavaScript leaves out is `None`.
- If one fails, JavaScript gets an `Error` with its message.
- `native::Bytes` is an `ArrayBuffer` in JavaScript, for binary data.

For types of your own, add `serde` to `Cargo.toml`:

```toml title="Cargo.toml"
[dependencies]
serde = { version = "1", features = ["derive"] }
```

## Events

An `Emitter` sends values to JavaScript, from any thread:

```rust title="src/main.rs"
use std::{thread, time::Duration};
use thinpane::native::{Emitter, Module};

fn clock() -> Module {
    let ticks = Emitter::new();
    let module = Module::new("Clock").event("onTick", &ticks);
    thread::spawn(move || {
        let mut seconds = 0;
        // Until the app ends or reloads.
        while ticks.emit(seconds).is_ok() {
            thread::sleep(Duration::from_secs(1));
            seconds += 1;
        }
    });
    module
}
```

```tsx title="App.tsx"
import {useEffect, useState} from 'react';
import {
  Text,
  TurboModuleRegistry,
  type EventSubscription,
  type TurboModule,
} from 'react-native';

interface Clock extends TurboModule {
  onTick(listener: (seconds: number) => void): EventSubscription;
}

const Clock = TurboModuleRegistry.getEnforcing<Clock>('Clock');

export default function App() {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const subscription = Clock.onTick(setSeconds);
    return () => subscription.remove();
  }, []);
  return <Text>{seconds}</Text>;
}
```

## Components

A component draws itself. It's made again whenever its properties change:

```rust title="src/main.rs"
use thinpane::native::{
    Component, Context, View,
    anyrender::{AntiAliasing, PaintScene, Scene},
    kurbo::{Affine, Circle},
    peniko::{Color, Fill},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Dot {
    /// 0xAARRGGBB.
    color: u32,
}

impl View for Dot {
    fn draw(&self, context: &Context) -> Scene {
        let [alpha, red, green, blue] = self.color.to_be_bytes();
        let center = context.size.to_rect().center();
        let radius = context.size.min_side() / 2.0;
        let mut scene = Scene::new();
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(red, green, blue, alpha),
            None,
            &Circle::new(center, radius),
            AntiAliasing::Enabled,
        );
        scene
    }
}

fn dot() -> Component {
    Component::view("Dot", |dot: Dot| dot)
}
```

List it next to the modules, with `components: vec![dot()]`. For JavaScript it needs a file
whose name ends in `NativeComponent`:

```ts title="DotNativeComponent.ts"
import {
  codegenNativeComponent,
  type ColorValue,
  type ViewProps,
} from 'react-native';

interface NativeProps extends ViewProps {
  color: ColorValue;
}

export default codegenNativeComponent<NativeProps>('Dot');
```

It has the styles of any other view, and its size comes from them:

```tsx title="App.tsx"
import Dot from './DotNativeComponent';

export default function App() {
  return <Dot color="tomato" style={{width: 80, height: 80}} />;
}
```
