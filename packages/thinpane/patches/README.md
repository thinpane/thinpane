# Patches

Fixes to upstream code, carried here until they land. They're for the versions in
`package.json`, and never change `node_modules`. CMake applies those of C++ to a copy when it
builds, and `js/patch.js` puts JavaScript files with the changes in `js/patched`, which Metro
uses instead.

To change one, edit a copy of the package in a Git repository, and make the patch with
`git diff`. Then run `node js/patch.js`, as `pnpm install` only does when it has something to
install.

| Patch | Fix | Upstream |
|---|---|---|
| `hermes` | Except on Android, macOS and iOS, `Intl.NumberFormat`, `Intl.DateTimeFormat`'s `formatToParts`, `toLocaleUpperCase` and `toLocaleLowerCase` are only placeholders, `Intl.DateTimeFormat` ignores some options, like `hour12` with `timeStyle`, naming a language takes a slow search each time, and on Windows `Intl` doesn't compile, as the copies of ICU's headers there are incomplete | Not proposed yet |
| `react-native` | Two headers use fixed-width integers without including `<cstdint>`, which fails with GCC 16's standard library | Not proposed yet |
| `react-native` | JavaScript's garbage collector doesn't know how much memory native views take, so it lets too many old ones pile up | [Merged, #59702](https://github.com/react/react-native/pull/59702) |
| `react-native` | Views inside text are a physical pixel too wide and too tall, which blurs images | Not proposed yet |
| `react-native` | `onTextLayout` and aligning text by its baseline only work on Android and iOS | [Merged, #60336](https://github.com/react/react-native/pull/60336), without its tests |
| `react-native` | `cursor` does nothing on a `Text` inside another | [Reported, #1048](https://github.com/react-native-community/discussions-and-proposals/issues/1048). Upstream it also needs tests, and what Android serializes and debugging prints |
| `react-native` | An uncaught error makes JavaScript forget all the work that waits, like events and answers from servers, since 0.88, which breaks apps that keep running | Not proposed yet: it [was done on purpose](https://github.com/react/react-native/pull/58129) |
| `react-native` | When a window is resized while React's changes are being laid out, it can keep the old layout until something else changes | [Merged, #59984](https://github.com/react/react-native/pull/59984), without its tests |
| `react-native` | When a view gets under a mouse that didn't move, the platform can't say so without reporting a move | Not proposed yet |
| `react-native` | Outside of Android and iOS, `TextInput` shows nothing and can't be focused, instead of using the same native component as Android | Not proposed yet |
| `react-native` | `TextInput` has no `onPaste` and `acceptPasteTypes`, so apps can't take pasted images and files | [Open, #60764](https://github.com/react/react-native/pull/60764), without its tests, types and what's for Android and iOS. Its two new JavaScript files are in `TextInput.js` here. `uri` and `path` of the files, and `directories`, are ours |
| `react-native` | `FileReader` takes half a second to read 8 MB as an `ArrayBuffer`, and so does `arrayBuffer` of `fetch`'s responses | [Open, #58031](https://github.com/react/react-native/pull/58031), only the JavaScript. The native part is in `crates/runtime/cpp/blobs.cpp` |
| `react-native` | `Blob` has no `arrayBuffer`, `bytes` and `text` | [Open, #60980](https://github.com/react/react-native/pull/60980), where they read in another way. Without making blobs of bytes, which is also in there |
| `react-native` | Outside of Android and iOS, `ScrollView` ignores `pagingEnabled` | Not proposed yet |
| `react-native` | Outside of Android and iOS, `ScrollView` ignores `refreshControl` | Not proposed yet |
| `react-native` | Outside of Android and iOS, `LogBox` has a header that's too low, and no fixed-width font for code | Not proposed yet |
| `react-native` | Errors of promises that nothing catches are reported with the place in React Native that reports them, instead of where they come from | Not proposed yet |
| `virtualized-lists` | Lists place sticky headers at 0 when measuring them, since 0.70, so a `SectionList` can go blank for a moment while scrolling | [Open, #59199](https://github.com/react/react-native/pull/59199) |
| [`winit@0.31.0-beta.5`](https://github.com/thinpane/winit) | On Wayland, apps can't say which part of a window is its shadow, or know at which sides it's tiled. They can't have the title bar of the desktop without one of winit's where there's none. Copying fails until a key or the mouse is used, if there's only a touchscreen. On Windows, touchpads look like a mouse wheel, so scrolling with one isn't smooth and doesn't tell when fingers are lifted. It's a fork, which `cargo/config.toml` points at | Wayland: [open for 0.30, #4824](https://github.com/rust-windowing/winit/pull/4824), which we moved to 0.31, with four changes of ours that aren't proposed yet: windows keep their size after being maximized, the shadow lets the mouse through, winit's own title bar can be left out, and touches count as input for the clipboard. Windows: not proposed yet, [asked for in #4602](https://github.com/rust-windowing/winit/issues/4602) |
| [`anyrender_skia@0.14.0`](https://github.com/thinpane/anyrender) | With OpenGL, closing or resizing a window can delete or create Skia's objects in the context of another, which crashes. Some drivers also draw as fast as they can instead of waiting for the screen. With Direct3D, the last frame is stretched when a window grows, and in full screen the mouse cursor with it. It also keeps so few fonts that text in many colors is slow. It's a fork too | Proposed: [#294](https://github.com/DioxusLabs/anyrender/pull/294), [#295](https://github.com/DioxusLabs/anyrender/pull/295), [#296](https://github.com/DioxusLabs/anyrender/pull/296) and [#297](https://github.com/DioxusLabs/anyrender/pull/297) |
