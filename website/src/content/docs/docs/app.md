---
title: Set up your app
description: An app's name, size, background and fonts.
---

What an app is called is in `app.json`:

```json title="app.json"
{
  "id": "com.example.my-app",
  "name": "My app"
}
```

| Field | What it's for |
| --- | --- |
| `id` | A domain of yours backwards, and the app's name. The app's files are kept under it, so don't change it once others use the app. |
| `name` | The app's name for people. It's the window's title, until the app [gives it another](/docs/windows/#title). |

The rest of what has to be known before any JavaScript runs is in `src/main.rs`:

```rust title="src/main.rs"
use thinpane::{App, Background};

thinpane::run(&App {
    details: include_str!("../app.json"),
    width: 800,
    height: 600,
    min_width: 320,
    min_height: 240,
    background: Background {
        light: 0xffffff,
        dark: 0x16181c,
    },
    component: "App",
    native: &[thinpane_packages::native],
    ..App::default()
})
```

`details` and `component` are needed. `..App::default()` fills in what's left out.

| Field | What it's for |
| --- | --- |
| `details` | What's in `app.json`. |
| `width`, `height` | The window's size when it opens, in logical pixels and without the title bar. Some systems choose it themselves. 800 by 600 by default. |
| `min_width`, `min_height` | How small the user can make it. No limit by default. |
| `title_bar` | `System`, the default, or `Custom` to [draw your own](/docs/windows/#your-own-title-bar). |
| `background` | What windows show until the app has drawn something, in light and dark mode. Use the app's own colors, so that nothing flashes when it starts. White by default. |
| `component` | The name that `index.ts` registers. |
| `bundle` | The file with the app's JavaScript, if it isn't `index.bundle` next to the program. While you develop, it comes from Metro instead. |
| `fonts` | [Font files](#fonts) that come with the app. |
| `native` | The [Rust parts of packages](/docs/native-code/#packages), and [functions and components of your own](/docs/native-code/). |

`npm start` only follows edits of JavaScript. After changing Rust, or installing a
package that [has some](/docs/native-code/#packages), quit with `q` and start it again.

Built apps read parts of `bundle` while they run, like those of the program itself. To update an
app that may be running, put new files in place of the old ones, by renaming or after deleting
them. Writing into the old bundle, like `cp` does, can crash the app. On Windows, close the app
first, as it can keep its files from being replaced.

## Fonts

Put TrueType or OpenType files next to the app, and list them:

```rust
fonts: &[Path::new("fonts/Inter.ttf")],
```

`fontFamily` takes the name of the font's family, or of its file without the extension:

```tsx
<Text style={{fontFamily: 'Inter'}}>Hello</Text>
```

The app doesn't start if a file is missing, so copy the folder next to it, to `target/debug`
while you develop and to `target/release` for a release.
