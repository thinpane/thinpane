# Thinpane

A way to build desktop apps with React Native, without Electron's overhead. One
codebase runs on Linux, Windows and macOS. It is for anyone starting a desktop
app, whether or not they have used React Native before.

This is a private prototype, to be open-sourced when mature: no CLI, docs site or
router yet. It succeeds react-native-gtk, and is cross-platform.

The repository holds the framework and a Telegram client that drives what we
build. The client is a slice: chat list, one conversation, composer. Nothing
specific to Telegram goes into the framework.

## Architecture

React → Fabric + Yoga → mount operations → a thin view tree in Rust → GPU

- Fabric's tree is the source of truth for structure, props and layout. Ours
  mirrors only what drawing, input and accessibility need, and adds what Fabric
  doesn't have: scroll offsets, running animations and caches.
- Yoga is the only layout engine. There is no UI framework underneath.
- The host is in Rust. C++ stays a thin layer around Hermes and ReactCommon,
  bridged with cxx: batched mount operations, typed events (no JSON), and
  synchronous text measurement, possibly off the main thread.
- Drawing goes through AnyRender with Vello GPU, so we can switch to Skia.
- winit for windows, AccessKit for accessibility.
- Parley both measures and draws text. Drawing reuses the layout made for
  measuring whenever the width matches.
- Redraw only what changed, and nothing while idle.

## Steps

Stop after each step to show the result.

1. **React on screen.** Hermes and Fabric running, with a View, a Text and a
   Pressable that updates state, in a window drawn by Vello GPU, on Linux.
2. **Chat list and conversation** on recorded data, scrolling smoothly. Measure
   startup and memory, and time each frame by stage: JavaScript, layout,
   mounting, drawing.
3. **TDLib** as a native module, with real chats.
4. **The composer**: a multiline text input with selection, clipboard, input
   methods and a screen reader.
5. **Real testing on Windows and macOS**, then decide whether to continue.

## Building

Needs Rust, Node, pnpm, Clang, CMake, Ninja and, on Linux, the development
packages of ICU and libxkbcommon.

```sh
pnpm install
cargo test
pnpm counter   # a demo app
```

The first build compiles Hermes and React Native's C++, which takes minutes.
On Linux, the tests also run the counter in an invisible window, which needs a GPU.
Changes to React Native go through `pnpm patch` and are listed in
`patches/README.md`.

## Rules

- Correct and simple beats fast to write. No workarounds or hacky fixes.
- Prefer upstream code unmodified. When something upstream is broken, the right
  fix is a proper change proposed upstream, not a hack on our side. Until it
  lands we can carry that same change as a small patch, listed with its upstream
  link. React Native JavaScript modules with no desktop version are replaced
  through Metro's resolver.
- Remove what's unused.
- Check current versions and docs of libraries; don't rely on memory.
- Ask for missing tools to be installed instead of working around them.
- Short commit messages, with no attribution lines.
- Never spend money on CI. For now everything is built and tested locally on
  Linux; Windows and macOS stay unverified until they have been run, so say so.
- Credentials and session data stay out of git.
- Benchmarks and tests use only the recorded data, which contains no real people's
  messages.
