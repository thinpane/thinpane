---
title: Clipboard
description: Copy and paste text and HTML, with the API of expo-clipboard.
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
clipboard = { package = "thinpane-clipboard", path = "node_modules/@thinpane/clipboard" }
```

And to the app in `src/main.rs`:

```rust
native: &[clipboard::native],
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

## When it fails

| Code | Why |
| --- | --- |
| `ERR_COPY_FAILURE` | The system doesn't let the app copy. |
| `ERR_PASTE_FAILURE` | The app that copied didn't say what within 3 seconds, or something else failed. |

## What's missing

There are no images yet, and nothing tells when the clipboard changes. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/clipboard#whats-different-from-expos).
