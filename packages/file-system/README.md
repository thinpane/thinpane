# @thinpane/file-system

Reads and writes files in [Thinpane](https://github.com/thinpane/thinpane) apps, with the API of
[`expo-file-system`](https://docs.expo.dev/versions/latest/sdk/filesystem/).

```sh
npm install @thinpane/file-system
```

Add it to `Cargo.toml`:

```toml
[dependencies]
thinpane-file-system = { path = "node_modules/@thinpane/file-system" }
```

And to `src/main.rs`:

```rust
native: &[thinpane_file_system::native],
```

Then use it in JavaScript:

```ts
import {File, Paths} from '@thinpane/file-system';

const file = new File(Paths.document, 'note.txt');
await file.write('Hello');
console.log(await file.text());
```

## What's different from Expo's

- `File` and `Directory` also take full paths, like `/home/me/note.txt`.
- They also have a `path`, like `/home/me/a note.txt`, next to their `uri`.
- `Paths.document` is a folder of the app's own, not the one with the user's documents.
- `Paths.bundle` is the folder with the files that come with the app.
- `File.pickFileAsync` fails if there's no dialog. Expo's says that the user canceled it.
- When the user cancels `Directory.pickDirectoryAsync`, the error's `code` is
  `ERR_PICKER_CANCELLED`, like Expo's on Android.
- `Paths.relative` and `Paths.normalize` give paths without a slash at the end.

These are missing:

- Streams, and what needs them: `readableStream`, `writableStream`, `stream`, `slice` and
  `formData`.
- `watch`, `preview` and `canPreview`.
- Downloads and uploads, which `fetch` can do with `bytes` and `write`.
- What Expo deprecated, like `md5`, and its `legacy` API.
