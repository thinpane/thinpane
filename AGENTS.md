# Thinpane

A way to build desktop apps with React Native, without Electron's overhead. One
codebase runs on Linux, Windows and macOS. It is for anyone starting a desktop
app, whether or not they have used React Native before.

It's in early development: no router yet, and the website isn't published. It succeeds
react-native-gtk, and is cross-platform.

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

## Folders

- `packages`: what's published on npm, each in a folder of its own. `thinpane` has the Rust crates
  and the C++, as apps compile them.
- `examples`: apps that use them like any other.
- `tests`: tests of apps in windows, and what tests share. The others are next to what they test.
- `website`: the website, with the docs.

## Goals

- Plain React Native code works on the desktop: the same components, styles and
  APIs, with mobile-only ones failing clearly or doing nothing.
- It feels native: smooth scrolling, good text input, input methods and screen
  readers.
- It stays light: fast startup, low memory and no work while idle, all measured.
- Every feature is tested the way a user meets it, in a real window.

## Building

`README.md` says what's needed, and how to run the counter. Besides that:

```sh
cargo test
cargo bench   # how fast frames are drawn, on Linux
```

The first build compiles Hermes and React Native's C++, which takes minutes.
On Linux, the tests also run apps in invisible windows, which needs a GPU. How
things are drawn is compared with the pictures in
`tests/window-tests/tests/screenshots`. `UPDATE_SCREENSHOTS=1 cargo test`
accepts new ones: look at them before committing.
A test makes an app with `create-thinpane` and builds it, which takes minutes. Run it when the
package, the template or the build changes. Another packages the counter, which also needs
Podman or Docker:

```sh
cargo test -- --ignored
```

`packages/terminal` needs Ghostty's terminal, which isn't in Git. Build it once in a new clone, with
Zig 0.17.1 and bindgen (`cargo install bindgen-cli`):

```sh
packages/terminal/ghostty/build.sh
```

That's only for Linux. Elsewhere, or without it, leave out what needs it:

```sh
cargo test --workspace --exclude terminal --exclude thinpane-terminal --exclude window-tests
```

`pnpm install` sets up all of the npm packages here, as `pnpm-workspace.yaml` lists them. It also has
the versions that several of them use. Pack ours with `pnpm pack`, which writes those into them.

The website, with the docs, is in `website`:

```sh
cd website
pnpm start      # shows edits as you make them
pnpm run build  # checks it and builds it
```

Changes to React Native are patches, which `packages/thinpane/patches/README.md` lists and
explains.

## Rules

- Correct and simple beats fast to write. No workarounds or hacky fixes.
- Prefer upstream code unmodified. When something upstream is broken, the right
  fix is a proper change proposed upstream, not a hack on our side. Until it
  lands we can carry that same change as a small patch, listed with its upstream
  link. React Native JavaScript modules with no desktop version are replaced
  through Metro's resolver.
- Remove what's unused.
- What works in another way than in React Native, or not at all, is in the docs'
  `differences.md`, and what the `thinpane` package has is in `api.md`. Keep both up to date.
- Check current versions and docs of libraries; don't rely on memory.
- Ask for missing tools to be installed instead of working around them.
- Short commit messages, with no attribution lines.
- Never spend money on CI. For now everything is built and tested locally on
  Linux; Windows and macOS stay unverified until they have been run, so say so.
- Credentials and session data stay out of git.
- Benchmarks and tests use only the recorded data, which contains no real people's
  messages.
