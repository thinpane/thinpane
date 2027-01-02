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

`thinpane drive start` opens the app as `npm start` does, prints what's in it, and keeps it open:

```sh
npx thinpane drive start
```

```text
The app logs to target/thinpane-drive.log

window "My app" focused
  text "Hello from React Native"
  text "Edit App.tsx, and the window follows."
  button "Pressed 0 times"
```

Then `thinpane drive` uses it, as each line says:

```sh
npx thinpane drive 'click "Pressed 0 times"' elements
```

Longer scripts can be the standard input instead:

```sh
npx thinpane drive <<'END'
click button "Pressed 1 times"
wait "Pressed 2 times"
screenshot out.png
END
```

The app follows edits meanwhile. `npx thinpane drive stop` closes it, and so do 30 minutes without
a script. Each folder can have one app open.

| Command | What it does |
| --- | --- |
| `elements` | Prints everything in the windows, each below what it's in. |
| `elements list "Chats"` | Prints only some of it: all that match, with what's in them. |
| `click button "Send"` | Clicks in the middle of something. |
| `right-click field "Message"` | The same with the right button. The menu of a field is among the elements then. |
| `hover button "Send"` | Leaves the mouse on something, which can be disabled, to see its tooltip. |
| `drag "Edge" by 50 0` | Drags something by its middle, this far to the right and down. |
| `drag "a.txt" to list "Files"` | Drags something to the middle of something else, which has to be in view. |
| `type field "Message" "Hello"` | Clicks on a field, and types at the end of what's in it. Without a field, it types into what has the keyboard. |
| `key ctrl+enter` | Presses a key, while others are held. |
| `scroll list "Chats" 3` | Turns the wheel over something, by this many clicks. `-3` scrolls up. |
| `wait text containing "Sent"` | Waits until there is any. |
| `gone button "Stop"` | Waits until there's none. |
| `pause 1` | Lets the app go on for this many seconds. It's for what only a screenshot shows, like a tooltip that opens late. For anything else, `wait` is faster and says what's missing. |
| `screenshot out.png` | Saves what the window with the keyboard shows. That's the last one that opened or was clicked. |

Elements are written as `elements` prints them, or with only a part of that: `"Send"`,
`button "Send" focused`, `button "Send" not disabled`, `button "Save" hint "In a new file"`,
`slider "Volume" 40`, `field "Message" with "Hello"` or `dialog`. If several match, a number says which: `button "Revoke" #2`.

Each command waits for what it needs, for 10 seconds or for `--timeout <seconds>`. The first
that fails ends the script, and says why. If nothing matches, it prints what comes closest, and if
several do, how to tell them apart. The app stays open for the next. Nothing is clicked that's behind something else
to press, unless screen readers aren't told about that. Of long lists, only what's in
view can be found, and what's next to it. Scroll to the rest first.

An error that the app doesn't catch ends the script too, and says where it comes from. If there
was one since the last script, the next one tells about it first.

What the app prints goes to `target/thinpane-drive.log`, which each app starts anew. Scripts only
say how much there is, like `Logged 1 error and 3 other lines: target/thinpane-drive.log`. Warnings
are among the other lines. If the app doesn't start, or ends, they print how the log ends.

Scripts go on if `drag` or `scroll` change nothing, but say `no element changed`.

In development, React Native shows warnings over the app. It doesn't while scripts use it, as they
are in the log. `Platform.isTesting` is `true` then.

Nothing is drawn between scripts, so animations go on with the next one.

To use an app that's already built, put it after `--`. `--size` sets the window's size:

```sh
npx thinpane drive start --size 1100x720 -- target/release/my-app
```

The app starts as if it were just installed: its data, settings and caches go to a temporary folder,
which is removed when it closes. Its `HOME` is in there too, so nothing it does changes the user's
files, or uses their accounts. To keep them for the next start, or to look at them, give them a
folder:

```sh
npx thinpane drive start --files target/some-user
```

It has the folders `home`, `data`, `config`, `cache` and `state`, which the app and what it starts
find as `HOME`, `XDG_DATA_HOME` and so on. `--env` sets others, or any variable. If the app starts
programs that need the user's accounts or tools, give it the real `HOME`:

```sh
npx thinpane drive start --env HOME="$HOME" --env LANGUAGE=it
```

The app has an [empty keyring](/docs/secrets/) of its own, never the user's. It's forgotten when the
app closes, even with `--files`. Its [notifications](/docs/notifications/) aren't shown on the real
desktop either.

`thinpane start` and Cargo still use the usual folders, as only the app gets the others, and
the variables. That's why a `runner` for Cargo isn't used here. What's after `--` gets them itself, so
it can't be something that builds the app.

## From tests in Rust

The same is there for `cargo test`:

```toml title="Cargo.toml"
[target.'cfg(target_os = "linux")'.dev-dependencies]
thinpane-testing = { path = "node_modules/thinpane/crates/testing" }
```

```rust title="tests/window.rs"
#![cfg(target_os = "linux")]

use std::process::Command;
use thinpane_testing::{App, Role::{Button, Field}};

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

`hover_on`, `right_click_on`, `drag_by`, `drag_to` and `scroll_on` do the same as in scripts.

Each app gets an empty keyring, never the user's. To start an app again with what it saved, or to
lock the keyring, give it one:

```rust
use thinpane_testing::{Answer, App, Keyring};

let keyring = Keyring::default();
let mut app = App::launch_with_keyring(command(), 800, 600, 1.0, &keyring);
app.click_on("Sign in");
app.wait_for_element("Signed in");
app.close();

keyring.lock();
let mut app = App::launch_with_keyring(command(), 800, 600, 1.0, &keyring);
app.answer_keyring(Answer::Unlock);
app.wait_for_element("Signed in");
```

`answer_keyring` waits until the app needs the locked keyring. `Answer::Cancel` is for a user who
doesn't unlock it, and `Keyring::missing()` for a desktop without any.

[Notifications](/docs/notifications/) never get to the real desktop. Tests can check them, and click
or close them like the user does:

```rust
let notification = app.wait_for_notification("Ada");
assert_eq!(notification.body, "Lunch?");
app.click_notification_button("Ada", "Reply");
app.wait_for_element(Field.named("Message"));
assert!(app.is_focused());
```

`click_notification` clicks outside its buttons, and `dismiss_notification` closes it.

When something isn't there, tests print everything that is. They also fail when the app doesn't
catch an error, unless they call `app.allow_errors()`.

The app needs its bundle first, which `npx thinpane bundle target/debug/index.bundle` makes.
