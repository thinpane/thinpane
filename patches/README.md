# Patches

Fixes to upstream code, carried here until they land.

| Patch | Fix | Upstream |
|---|---|---|
| `hermes` | Except on Android, macOS and iOS, `Intl.NumberFormat`, `Intl.DateTimeFormat`'s `formatToParts`, `toLocaleUpperCase` and `toLocaleLowerCase` are only placeholders, `Intl.DateTimeFormat` ignores some options, like `hour12` with `timeStyle`, naming a language takes a slow search each time, and on Windows `Intl` doesn't compile, as the copies of ICU's headers there are incomplete | Not proposed yet |
| `react-native@0.89.1` | Two headers use fixed-width integers without including `<cstdint>`, which fails with GCC 16's standard library | Not proposed yet |
| `react-native@0.89.1` | JavaScript's garbage collector doesn't know how much memory native views take, so it lets too many old ones pile up | [Merged, #59702](https://github.com/react/react-native/pull/59702) |
| `react-native@0.89.1` | Views inside text are a physical pixel too wide and too tall, which blurs images | Not proposed yet |
| `react-native@0.89.1` | `onTextLayout` and aligning text by its baseline only work on Android and iOS | [Merged, #60336](https://github.com/react/react-native/pull/60336), without its tests |
| `react-native@0.89.1` | An uncaught error makes JavaScript forget all the work that waits, like events and answers from servers, since 0.88, which breaks apps that keep running | Not proposed yet: it [was done on purpose](https://github.com/react/react-native/pull/58129) |
| `react-native@0.89.1` | Outside of Android and iOS, `TextInput` shows nothing and can't be focused, instead of using the same native component as Android | Not proposed yet |
| `react-native@0.89.1` | Outside of Android and iOS, `ScrollView` ignores `pagingEnabled` | Not proposed yet |
| `react-native@0.89.1` | Outside of Android and iOS, `ScrollView` ignores `refreshControl` | Not proposed yet |
| `react-native@0.89.1` | Outside of Android and iOS, `LogBox` has a header that's too low, and no fixed-width font for code | Not proposed yet |
| `@react-native/virtualized-lists@0.89.1` | Lists place sticky headers at 0 when measuring them, since 0.70, so a `SectionList` can go blank for a moment while scrolling | [Open, #59199](https://github.com/react/react-native/pull/59199) |
| [`winit@0.30.13`](https://github.com/thinpane/winit/tree/windows-touchpad) | On Windows, touchpads look like a mouse wheel, so scrolling with one isn't smooth and doesn't tell when fingers are lifted. It's a branch of a fork, which `Cargo.toml` points at | Not proposed yet, [asked for in #4602](https://github.com/rust-windowing/winit/issues/4602) |
