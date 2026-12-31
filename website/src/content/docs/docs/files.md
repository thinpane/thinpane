---
title: Files
description: Read and write files with the API of expo-file-system, and take those dropped on the window.
---

`@thinpane/file-system` has the API of
[`expo-file-system`](https://docs.expo.dev/versions/latest/sdk/filesystem/), in a package of its
own:

```sh
npm install @thinpane/file-system
```

Add its Rust part to `Cargo.toml`:

```toml title="Cargo.toml"
[dependencies]
file_system = { package = "thinpane-file-system", path = "node_modules/@thinpane/file-system" }
```

And to the app in `src/main.rs`:

```rust
native: &[file_system::native],
```

## Reading and writing

A `File` is only an address, so the file doesn't have to be there yet:

```ts
import {File, Paths} from '@thinpane/file-system';

const file = new File(Paths.document, 'note.txt');
await file.write('Hello');
await file.write(', world', {append: true});
console.log(await file.text());
```

- `text`, `json`, `base64`, `bytes` and `arrayBuffer` read all of a file.
- `write` takes text or binary data, and replaces what's there.
- `textSync`, `writeSync` and the others with `Sync` make the app wait, so they're only for small
  files.
- `open` is for reading and writing parts of a file. Call `close` on what it returns.

## Folders

```ts
import {Directory, Paths} from '@thinpane/file-system';

const folder = new Directory(Paths.cache, 'thumbnails');
folder.create({idempotent: true});
for (const entry of folder.list()) {
  console.log(entry.name, entry instanceof Directory);
}
```

| Folder | For |
| --- | --- |
| `Paths.document` | What the app keeps. It's the app's own, not the one with the user's documents. |
| `Paths.cache` | What can be made again. The user or the system may delete it. |
| `Paths.bundle` | The program, and the files that come with it. |

`File` and `Directory` also take full paths, like `new File('/home/me/note.txt')`.

## Picking files

The user picks files and folders in the dialogs of their system, which on Linux come from the
desktop portal:

```ts
import {Directory, File} from '@thinpane/file-system';

const {result, canceled} = await File.pickFileAsync({
  multipleFiles: true,
  mimeTypes: ['image/*', 'application/pdf'],
});
if (!canceled) {
  console.log(result.map(file => file.name));
}

const folder = await Directory.pickDirectoryAsync();
```

- Without `multipleFiles`, `result` is a single `File`.
- `initialUri` is the folder where the dialog starts.
- `pickDirectoryAsync` fails if the user cancels it, like Expo's. The error's `code` is then
  `ERR_PICKER_CANCELLED`, and with any other error the dialog couldn't open.

## Dropping files

Views with `onDrop` take files that the user drags there from another app, like the file manager.
That doesn't need the package:

```tsx title="App.tsx"
import 'thinpane'; // for the types
import {useState} from 'react';
import {Text, View} from 'react-native';

export default function App() {
  const [isOver, setIsOver] = useState(false);
  const [names, setNames] = useState<string[]>([]);
  return (
    <View
      onDragEnter={() => setIsOver(true)}
      onDragLeave={() => setIsOver(false)}
      onDrop={({nativeEvent: {dataTransfer}}) => {
        setIsOver(false);
        const {files, directories} = dataTransfer;
        setNames([...directories, ...files].map(({name}) => name));
      }}
      style={{flex: 1, padding: 20, backgroundColor: isOver ? 'gold' : 'white'}}>
      <Text>{names.join(', ') || 'Drop files here'}</Text>
    </View>
  );
}
```

- Each file is JavaScript's `File`, as when it's
  [pasted](/docs/clipboard/#pasting-in-a-text-field), and not the one of the package.
- Folders are in `directories`, each with a `name` and a `uri`. On the web they'd be in `files`.
- The `uri` of a file or folder is its address on the disk, which the package's `File` and
  `Directory` take, like `new Directory(directories[0].uri)`.
- `files` and `directories` are empty until the drop.
- If several views around the mouse have `onDrop`, only the innermost one is told. Moving over
  what's in it changes nothing.
- After a drop, there's no `onDragLeave`.
- `pageX` and `pageY` say where the mouse is in the window.
- Text, links and images from web pages can't be dropped.

React Native doesn't have these. The names are those of
[react-native-macos](https://github.com/microsoft/react-native-macos) and the web, except for
`directories`.

## What's missing

There are no streams, watching, downloads or uploads. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/file-system#whats-different-from-expos).
