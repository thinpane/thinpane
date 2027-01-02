---
title: Native code
description: Write functions, events and components for JavaScript in Rust.
---

Native code for Thinpane is written in Rust. Your own is a part of your app, in `src`, and that of
[packages](#packages) is added by itself.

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

Add it to the app in `main`, next to what packages have:

```rust
native: &[native, thinpane_packages::native],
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

### Changing by itself

What's on screen can also change without new properties, like when data arrives on another thread.
`context.redraw()` gives something to keep, which has the view drawn again from any thread:

```rust
let redraw = context.redraw();
std::thread::spawn(move || {
    // ...
    redraw.request();
});
```

Requests before the next frame are one, and a view that isn't shown isn't drawn.

### Typing and the mouse

A view that the user types in, scrolls or uses the mouse on returns something with the trait `Input`
from its `input` method. Each of that trait's methods can be left out:

```rust
impl View for Notes {
    // ...
    fn input(&self) -> Option<&dyn Input> {
        Some(self)
    }
}

impl Input for Notes {
    fn press_key(&self, key: &Key) -> KeyUse {
        // ...
        KeyUse::Used
    }
}
```

- It gets keys while it has the focus. In JavaScript, give it `focusable`, and its `ref` has
  `focus()`.
- Shortcuts with `whileTyping` come before its keys. Those without it only get the keys that it has
  no use for, which also move the focus or scroll.
- With a `cursor`, input methods type in it too.
- With `scroll`, it has scrollbars and scrolls like other views.

[`@thinpane/terminal`](https://github.com/thinpane/thinpane/tree/main/packages/terminal) uses all of
it.

## Packages

Packages with a Rust part, like [`@thinpane/sqlite`](/docs/databases/), only have to be installed.
`npm start`, `npm run build` and `npm run package` add those in the `dependencies` of your
`package.json`, and leave out those that you've uninstalled. They're in `thinpane_packages`, a crate
made in `.thinpane`, which Git ignores.

If you run Cargo without them in a new clone, it fails, as the crate isn't there yet:

```
error: no matching package named `thinpane-packages` found
```

Make it first, which also prints the packages that have a Rust part:

```sh
npx thinpane link
```

Installing one changes `Cargo.lock` too. Until you've run `npm start` or Cargo once and committed it,
builds with `--locked` fail.

Only your app's own `dependencies` are added. If a package needs another that has a Rust part,
install that one too.

### Make a package

Put a `Cargo.toml` next to its `package.json`, which has the crate's name:

```json title="package.json"
{
  "name": "my-clock",
  "thinpane": {"crate": "my-clock"}
}
```

```toml title="Cargo.toml"
[package]
name = "my-clock"
version = "1.0.0"
edition = "2024"

[dependencies]
# The one that comes with the app's `thinpane`.
thinpane-native = "*"
```

The crate has a public function called `native`. What's in `thinpane::native` for apps is in
`thinpane_native` here:

```rust title="src/lib.rs"
use thinpane_native::{Module, Native};

pub fn native() -> Native {
    Native {
        modules: vec![Module::new("MyClock")],
        ..Native::default()
    }
}
```

If you publish it, `Cargo.toml` and `src` have to be in the `files` of its `package.json`.

## Monorepos

If packages are installed in a folder above the app, change the paths to `node_modules` in the app's
`Cargo.toml` and `.cargo/config.toml`. For an app in `apps/desktop`, put `../../` in front of them.
The Rust parts of packages are found by themselves.

If the app is in a Cargo workspace, leave out `node_modules`, as Cargo would take the crates in it
for the workspace's own:

```toml title="Cargo.toml"
[workspace]
members = ["apps/*"]
exclude = ["node_modules"]
resolver = "3"
```

Cargo only uses the `[profile.release]` of the workspace's `Cargo.toml`, so move the app's there.
