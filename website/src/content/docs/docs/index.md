---
title: Get started
description: Make a desktop app with React Native, and run it.
---

Thinpane runs React Native apps on the desktop, without a browser inside. You use the same
components, styles and APIs as on phones, with a [few differences](/docs/differences/).

:::caution
Thinpane is in early development, and anything can still change. It's built and tested on
Linux, works on Windows 11, and has never been tried on macOS.
:::

## What you need

Rust, Node, Python, Clang, CMake and Ninja, and a few more things on each system.

### Linux

The development packages of ICU, libxkbcommon, Fontconfig and FreeType. On Fedora, that's:

```sh
sudo dnf install clang cmake ninja-build python3 \
  libicu-devel libxkbcommon-devel fontconfig-devel freetype-devel
```

Other distributions have the same under similar names. Apps run on Wayland only.

### Windows

- Visual Studio's Build Tools with the Windows SDK.
- LLVM's `bin` folder in the `PATH`.
- Smart App Control off, as it blocks what Cargo builds.
- Long paths on. As an administrator:

  ```powershell
  Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' LongPathsEnabled 1
  ```

## Make an app

```sh
npm create thinpane my-app
cd my-app
npm start
```

The first build compiles Hermes and React Native's C++, which takes minutes. Then a window opens.
Edit `App.tsx`, and the window follows.

In the terminal, `r` reloads the app, `j` debugs it and `q` quits.

| File | What it's for |
| --- | --- |
| `App.tsx` | What the app shows |
| `index.ts` | Registers it with React Native |
| `app.json` | Its [name](/docs/app/) |
| `src/main.rs` | Its [size, fonts and native code](/docs/app/) |

## Build it for release

```sh
npm run build
```

This makes `target/release/my-app`, which needs the files next to it. To give the app to others,
[package it](/docs/packaging/).

## Next

- [Set up your app](/docs/app/): its name, size, colors and fonts.
- [Windows](/docs/windows/): titles, closing, several windows and title bars of your own.
- [Keyboard and mouse](/docs/keyboard-and-mouse/): shortcuts, focus, hovering and cursors.
- [Native code](/docs/native-code/): functions and components in Rust.
- [Test your app](/docs/testing/): use it in an invisible window, from scripts or Rust.
- [API](/docs/api/): everything that the `thinpane` package has.
