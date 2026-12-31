# @thinpane/clipboard

Copies and pastes in [Thinpane](https://github.com/thinpane/thinpane) apps, with the API of
[`expo-clipboard`](https://docs.expo.dev/versions/latest/sdk/clipboard/). It hasn't been tried on
macOS and Windows yet.

```sh
npm install @thinpane/clipboard
```

Add it to `Cargo.toml`:

```toml
[dependencies]
clipboard = { package = "thinpane-clipboard", path = "node_modules/@thinpane/clipboard" }
```

And to `src/main.rs`:

```rust
native: &[clipboard::native],
```

Then use it in JavaScript:

```ts
import * as Clipboard from '@thinpane/clipboard';

await Clipboard.setStringAsync('Hello');
console.log(await Clipboard.getStringAsync());
```

## What's different from Expo's

- Errors have the `code` `ERR_COPY_FAILURE` or `ERR_PASTE_FAILURE`. Pasting fails if the app that
  copied doesn't answer for 3 seconds.
- On Wayland, apps can only copy once the user has clicked, touched or typed something in them, and
  what they copied may be gone once they close.
- The `android` and `ios` options of `setStringAsync` do nothing.

These are missing:

- Images: `getImageAsync`, `setImageAsync` and `hasImageAsync`.
- `addClipboardListener` and `removeClipboardListener`, and with them `ContentType`.
- `getUrlAsync`, `setUrlAsync` and `hasUrlAsync`, which Expo only has on Apple's systems.
- `ClipboardPasteButton` and `isPasteButtonAvailable`, which only iOS needs.
