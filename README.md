<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/name-dark.svg">
    <img src="assets/logo/name-light.svg" alt="Thinpane" width="360">
  </picture>
</h1>

**React Native for desktop apps, without a browser inside.**

One codebase, meant to run on Linux, Windows and macOS.

[Try it](#try-it) · [Make an app](#make-an-app) · [Status](#status) · [How it works](#how-it-works)

<img src="examples/counter/screenshot.png" alt="A window with a counter and two buttons" width="480">

</div>

> [!WARNING]
> Thinpane is in early development, and anything can still change. It isn't on npm yet.

## Why Thinpane

- **Plain React Native.** The same components, styles and APIs you use on phones.
- **No web view.** A small host in Rust draws your app on the GPU.
- **Made for the desktop.** Several windows, hover, keyboard focus, shortcuts, text
  selection, input methods, screen readers and native scrolling.
- **Good to work with.** Fast Refresh, React Native DevTools, TypeScript, and native modules
  and components in Rust.

```jsx
import {useState} from 'react';
import {AppRegistry, Button, Text, View} from 'react-native';
import {useShortcut} from 'thinpane';

function Counter() {
  const [count, setCount] = useState(0);
  useShortcut('Mod+R', () => setCount(0));
  return (
    <View>
      <Text>{count}</Text>
      <Button title="Add one" onPress={() => setCount(count + 1)} />
    </View>
  );
}

AppRegistry.registerComponent('Counter', () => Counter);
```

## Status

| Platform | State |
| --- | --- |
| **Linux** | Where it's built and tested, on Wayland only |
| **Windows 11** | Works, but is only tried by hand now and then |
| **macOS** | Has never been tried |

Most of React Native works. What's missing so far:

- Apps can only be packaged for Linux, as AppImages.
- Most libraries with native code of their own don't work. `react-native-svg` does, with
  [`@thinpane/svg`](packages/svg), and [`@thinpane/clipboard`](packages/clipboard),
  [`@thinpane/file-system`](packages/file-system),
  [`@thinpane/notifications`](packages/notifications),
  [`@thinpane/secure-store`](packages/secure-store) and [`@thinpane/sqlite`](packages/sqlite) are
  like Expo's. [`@thinpane/terminal`](packages/terminal) shows terminals, only on Linux so far.

## Try it

You need Rust, Node, pnpm, Python, Clang, CMake and Ninja, and a few more things on each
system:

<details>
<summary><b>Linux</b></summary>

The development packages of ICU, libxkbcommon, Fontconfig and FreeType.

</details>

<details>
<summary><b>Windows</b></summary>

- Visual Studio's Build Tools with the Windows SDK.
- LLVM's `bin` folder in the `PATH`.
- Smart App Control off, as it blocks what Cargo builds.
- Long paths on. As an administrator:

  ```powershell
  Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' LongPathsEnabled 1
  ```

</details>

Then, in a clone of this repository:

```sh
pnpm install
pnpm start
```

This opens the demo app in [`examples/counter`](examples/counter). The first build compiles
Hermes and React Native's C++, which takes minutes. After that, the app follows your edits. In
the terminal, `r` reloads it, `j` debugs it and `q` quits.

## Make an app

Until it's on npm, you can make a package from this repository and install that. After
`pnpm install` in it, go to the folder it's in:

```sh
pnpm -C thinpane/packages/thinpane pack --pack-destination ../../..
node thinpane/packages/create-thinpane/index.js my-app --no-install
cd my-app
npm install ../thinpane-0.0.0.tgz
```

Then, in `my-app`:

| Command | What it does |
| --- | --- |
| `npm start` | Runs the app, following your edits |
| `npm run build` | Makes `target/release/my-app`, which needs the files next to it |
| `npm run package` | Makes an AppImage, one file that others can open. It needs Podman or Docker |

## How it works

React Native's own C++ runs your app with Hermes, Fabric and Yoga. Instead of handing the
result to a phone's interface, it goes to a thin tree of views in Rust, which is drawn on the
GPU with Skia. There's no other UI framework underneath.

```
React → Fabric + Yoga → view tree in Rust → GPU
```

## License

[MIT](LICENSE)
