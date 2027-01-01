---
title: Clipboard
description: Copy and paste text, images and files, with the API of expo-clipboard.
---

Text fields and selected text copy and paste by themselves. To do it from code, there's
`@thinpane/clipboard`. It has the API of
[`expo-clipboard`](https://docs.expo.dev/versions/latest/sdk/clipboard/), in a package of its own:

```sh
npm install @thinpane/clipboard
```

:::note
It's only tested on Linux. On Windows and macOS, it hasn't been tried yet.
:::

Add its Rust part to `Cargo.toml`:

```toml title="Cargo.toml"
[dependencies]
thinpane-clipboard = { path = "node_modules/@thinpane/clipboard" }
```

And to the app in `src/main.rs`:

```rust
native: &[thinpane_clipboard::native],
```

Then use it in JavaScript:

```ts
import * as Clipboard from '@thinpane/clipboard';

await Clipboard.setStringAsync('Hello');
if (await Clipboard.hasStringAsync()) {
  console.log(await Clipboard.getStringAsync());
}
```

`getStringAsync` gives an empty text if no text was copied. On Wayland, apps can only copy once the
user has clicked, touched or typed something in them.

## HTML

Text with bold words, links or lists is copied as HTML:

```ts
import {StringFormat} from '@thinpane/clipboard';

await Clipboard.setStringAsync('<b>Hello</b>', {inputFormat: StringFormat.HTML});
const html = await Clipboard.getStringAsync({preferredFormat: StringFormat.HTML});
```

It's copied as plain text too, for apps that only paste that. `getStringAsync` also converts what
was only copied as the other of the two.

## Images

Images are addresses that `Image` can show, and are copied as files in Base64:

```tsx
const image = await Clipboard.getImageAsync({format: 'png'});
if (image) {
  console.log(image.size.width, image.size.height);
  // <Image source={{uri: image.data}} />
}

await Clipboard.setImageAsync(base64);
```

- `format` is `png` or `jpeg`, whatever the image was. `jpegQuality` is between 0 and 1.
- `getImageAsync` gives `null` if no image was copied. `hasImageAsync` tells it without reading the
  image.
- `setImageAsync` takes PNG, JPEG, WebP, BMP and GIF files, without `data:` in front.

## Files

What's copied in a file manager is files, even if they're images. Expo has nothing for them, so these
functions are only here:

```ts
import {File} from '@thinpane/file-system';

for (const uri of await Clipboard.getFilesAsync()) {
  console.log(new File(uri).name);
}

await Clipboard.setFilesAsync([file.uri]);
```

They're known by their `file://` addresses, like in [`@thinpane/file-system`](/docs/files/). Folders
are among them too. `hasFilesAsync` tells whether there are any.

## Pasting in a text field

A `TextInput` can take pasted images and files too, like the message box of a chat. That doesn't
need the package:

```tsx
import {TextInput} from 'react-native';

<TextInput
  acceptPasteTypes={['image/*', 'application/pdf']}
  onPaste={({nativeEvent: {clipboardData}}) => {
    for (const file of clipboardData.files) {
      console.log(file.name, file.type, file.size);
      // <Image source={{uri: URL.createObjectURL(file)}} />
    }
  }}
/>
```

- `acceptPasteTypes` has the MIME types that `files` can have. Without it, there's only text, which
  `clipboardData.getData('text/plain')` returns.
- Text is still pasted in the field, after `onPaste`. `preventDefault` can't stop that. Files are
  never pasted: it's up to the app what it does with them.
- If there are files that the field takes, their paths aren't pasted as text. If an app copied both
  a text and an image of it, like spreadsheets do, only the text is pasted.
- Each file is a `File`, which `fetch` can send, and which `arrayBuffer`, `bytes` and `text` read.
  One from a file manager stays on the disk until then, so reading fails if it's gone.
- Files from the disk also have a `uri` with their address and a `path`, and can be added to a
  `FormData`. An image that was copied has neither.
- With `inode/directory` in `acceptPasteTypes`, folders are in `clipboardData.directories`, each with a
  `name`, a `uri` and a `path`, as when they're [dropped](/docs/files/#dropping-files). `*/*` takes
  them too, with all files.

React Native doesn't have these yet. They're from
[a proposal](https://github.com/react/react-native/pull/60764), so they may still change. `uri`,
`path`, `directories` and the type of folders are ours.

## When it fails

| Code | Why |
| --- | --- |
| `ERR_COPY_FAILURE` | The system doesn't let the app copy, or it isn't an image or a file. |
| `ERR_PASTE_FAILURE` | The app that copied didn't say what within 3 seconds, or something else failed. |

## What's missing

Nothing tells when the clipboard changes. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/clipboard#whats-different-from-expos).
