# Thinpane

A way to build desktop apps with React Native, without Electron's overhead. One
codebase runs on Linux, Windows and macOS. It is for anyone starting a desktop
app, whether or not they have used React Native before.

This is a private prototype, to be open-sourced when mature: no CLI, docs site or
router yet. It succeeds react-native-gtk, and is cross-platform.

## Architecture

React → Fabric + Yoga → mount operations → a thin view tree in Rust → GPU

- Fabric's tree is the source of truth for structure, props and layout. Ours
  mirrors only what drawing, input and accessibility need, and adds what Fabric
  doesn't have: scroll offsets, running animations and caches.
- Yoga is the only layout engine. There is no UI framework underneath.
- The host is in Rust. C++ stays a thin layer around Hermes and ReactCommon,
  bridged with cxx: batched mount operations, typed events (no JSON), and
  synchronous text measurement, possibly off the main thread.
- Drawing goes through AnyRender with Skia, so the renderer can be swapped.
- winit for windows, AccessKit for accessibility.
- Parley both measures and draws text. Drawing reuses the layout made for
  measuring whenever the width matches.
- Redraw only what changed, and nothing while idle.

## Goals

- Plain React Native code works on the desktop: the same components, styles and
  APIs, with mobile-only ones failing clearly or doing nothing.
- It feels native: smooth scrolling, good text input, input methods and screen
  readers.
- It stays light: fast startup, low memory and no work while idle, all measured.
- Every feature is tested the way a user meets it, in a real window.
- A Telegram client, built on TDLib, is the flagship app and proves the framework
  on something real. Nothing specific to Telegram goes into the framework.

## Building

Needs Rust, Node, pnpm, Python, Clang, CMake, Ninja and, on Linux, the development
packages of ICU, libxkbcommon, Fontconfig and FreeType.

On Windows, it needs Visual Studio's Build Tools with the Windows SDK, and LLVM's
`bin` folder in the `PATH`. Smart App Control has to be off, as it blocks what Cargo
builds, and long paths on. As an administrator:

```powershell
Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' LongPathsEnabled 1
```

```sh
pnpm install
cargo test
pnpm counter   # a demo app
pnpm start     # the same, following edits: r reloads it, j debugs it, and q quits
cargo bench    # how fast frames are drawn, on Linux
```

The first build compiles Hermes and React Native's C++, which takes minutes.
On Linux, the tests also run apps in invisible windows, which needs a GPU. How
things are drawn is compared with the pictures in
`crates/window-tests/tests/screenshots`. `UPDATE_SCREENSHOTS=1 cargo test`
accepts new ones: look at them before committing.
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
