---
title: Set up your app
description: An app's name, size, background and fonts, in src/main.rs.
---

What has to be known before any JavaScript runs is in `src/main.rs`:

```rust title="src/main.rs"
host::run(&App {
    id: "com.example.my-app",
    title: "My app",
    width: 800,
    height: 600,
    min_width: 320,
    min_height: 240,
    title_bar: TitleBar::System,
    background: Background {
        light: 0xffffff,
        dark: 0x16181c,
    },
    component: "App",
    bundle: &bundle,
    fonts: &[],
    native: &[],
})
```

| Field | What it's for |
| --- | --- |
| `id` | A domain of yours backwards, and the app's name. The app's files are kept under it, so don't change it once others use the app. |
| `title` | The window's title, until the app [gives it another](/docs/windows/#title). |
| `width`, `height` | The window's size when it opens, in logical pixels and without the title bar. Some systems choose it themselves. |
| `min_width`, `min_height` | How small the user can make it. |
| `title_bar` | `System`, or `Custom` to [draw your own](/docs/windows/#your-own-title-bar). |
| `background` | What windows show until the app has drawn something, in light and dark mode. Use the app's own colors, so that nothing flashes when it starts. |
| `component` | The name that `index.ts` registers. |
| `fonts` | [Font files](#fonts) that come with the app. |
| `native` | [Functions and components in Rust](/docs/native-code/). |

`npm start` only follows edits of JavaScript. After changing Rust, quit with `q` and start it
again.

## Fonts

Put TrueType or OpenType files next to the app, and list them:

```rust
let fonts = env::current_exe()?.with_file_name("fonts");
let inter = fonts.join("Inter.ttf");
```

```rust
fonts: &[&inter],
```

`fontFamily` takes the name of the font's family, or of its file without the extension:

```tsx
<Text style={{fontFamily: 'Inter'}}>Hello</Text>
```

The app doesn't start if a file is missing, so copy the folder next to it, to `target/debug`
while you develop and to `target/release` for a release.
