---
title: Test your app
description: Use an app in an invisible window, from a script or from tests in Rust.
---

Your app can be used without showing it, by a script, an agent or a test. It draws with the GPU
like in a real window, and what to click on is found by what screen readers are told. What can't
be found that way needs an `accessibilityLabel`, which also helps the people who use one.

:::note
This only works on Linux. It needs a GPU, but no screen.
:::

## From a script

`thinpane drive` starts the app, does what each line on its standard input says, and closes the
app again:

```sh
npx thinpane drive <<'END'
elements
click button "Pressed 0 times"
wait "Pressed 1 times"
screenshot out.png
END
```

`elements` prints what's in the windows:

```text
window "My app" focused
  text "Hello from React Native"
  text "Edit App.tsx, and the window follows."
  button "Pressed 0 times"
```

| Command | What it does |
| --- | --- |
| `elements` | Prints everything in the windows, each below what it's in. |
| `click button "Send"` | Clicks in the middle of something. |
| `type field "Message" "Hello"` | Clicks on a field, and types at the end of what's in it. Without a field, it types into what has the keyboard. |
| `key ctrl+enter` | Presses a key, while others are held. |
| `scroll list "Chats" 3` | Turns the wheel over something, by this many clicks. `-3` scrolls up. |
| `wait text containing "Sent"` | Waits until there is any. |
| `gone button "Stop"` | Waits until there's none. |
| `screenshot out.png` | Saves what the window with the keyboard shows. That's the last one that opened or was clicked. |

Elements are written as `elements` prints them, or with only a part of that: `"Send"`,
`button "Send" focused`, `button "Send" not disabled`, `button "Save" hint "In a new file"`,
`slider "Volume" 40`, `field "Message" with "Hello"` or `dialog`. If several match, a number says which: `button "Revoke" #2`.

Each command waits for what it needs, for 10 seconds or for `--timeout <seconds>`. The first
that fails ends the script, and says why and what's in the windows. An error that the app doesn't
catch ends it too, also when the app can't start. Nothing is clicked that's behind something else
to press, unless screen readers aren't told about that. Of long lists, only what's in
view can be found, and what's next to it. Scroll to the rest first.

By default, the app starts as with `npm start`. Another command goes after `--`, and `--size`
sets the window's size:

```sh
npx thinpane drive --size 1100x720 -- target/release/my-app < script.txt
```

The app uses its usual files. Start it with another `HOME` to keep them apart.

## From tests in Rust

The same is there for `cargo test`:

```toml title="Cargo.toml"
[target.'cfg(target_os = "linux")'.dev-dependencies]
test-compositor = { path = "node_modules/thinpane/crates/test-compositor" }
```

```rust title="tests/window.rs"
#![cfg(target_os = "linux")]

use std::process::Command;
use test_compositor::{App, Role::{Button, Field}};

#[test]
fn sends_messages() {
    let app = Command::new(env!("CARGO_BIN_EXE_my-app"));
    let mut app = App::launch(app, 800, 600, 1.0);
    app.type_into(Field.named("Message"), "Hello");
    app.click_on("Send");
    app.wait_until_gone(Button.named("Stop"));
    assert!(app.close().success());
}
```

Tests fail when the app doesn't catch an error, unless they call `app.allow_errors()`.

The app needs its bundle first, which `npx thinpane bundle target/debug/index.bundle` makes.
