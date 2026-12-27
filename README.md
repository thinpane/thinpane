<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/name-dark.svg">
    <img src="assets/logo/name-light.svg" alt="Thinpane" width="360">
  </picture>
</h1>

React Native for desktop apps, without a browser inside. One codebase is meant to run on
Linux, Windows and macOS.

<img src="examples/counter/screenshot.png" alt="A window with a counter and two buttons" width="480">

Your app is plain React Native: the same components, styles and APIs. React Native's own
C++ runs it with Hermes, Fabric and Yoga, and a small host in Rust draws it on the GPU with
Skia. There's no web view and no other UI framework underneath.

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

This is an early prototype, and anything can still change.

- **Linux** is where it's built and tested, mostly on Wayland.
- **Windows 11** works, but is only tried by hand now and then.
- **macOS** has never been tried.

Most of React Native works, with what a desktop needs: several windows, hover, keyboard
focus, shortcuts, text selection, input methods, screen readers and native scrolling. So do
Fast Refresh and React Native DevTools, and apps can have native modules in Rust.

What's missing so far:

- It isn't on npm yet, and there's nothing to package apps with.
- Libraries with native code of their own, like `react-native-svg`, don't work.

## Try it

You need Rust, Node, pnpm, Python, Clang, CMake and Ninja.

On Linux, you also need the development packages of ICU, libxkbcommon, Fontconfig and
FreeType.

On Windows, you also need Visual Studio's Build Tools with the Windows SDK, and LLVM's `bin`
folder in the `PATH`. Smart App Control has to be off, as it blocks what Cargo builds, and
long paths on. As an administrator:

```powershell
Set-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' LongPathsEnabled 1
```

Then:

```sh
pnpm install
pnpm counter   # a demo app
pnpm start     # the same, following edits: r reloads it, j debugs it, and q quits
```

The first build compiles Hermes and React Native's C++, which takes minutes. The app is in
[`examples/counter`](examples/counter).

## Make an app

Until it's on npm, you can make a package from this repository, after `pnpm install` in it, and
install that. In the folder it's in:

```sh
npm pack ./thinpane
node thinpane/create-thinpane/index.js my-app --no-install
cd my-app
npm install ../thinpane-0.0.0.tgz
npm start          # follows edits
npm run build      # makes target/release/my-app, which needs the files next to it
```

## License

[MIT](LICENSE)
