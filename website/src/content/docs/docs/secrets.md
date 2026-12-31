---
title: Secrets
description: Keep tokens and passwords in the system's keyring, with the API of expo-secure-store.
---

`@thinpane/secure-store` keeps small texts like tokens and passwords in the system's keyring. It
has the API of [`expo-secure-store`](https://docs.expo.dev/versions/latest/sdk/securestore/), in a
package of its own:

```sh
npm install @thinpane/secure-store
```

:::note
It's only tested on Linux. On Windows and macOS, it hasn't been tried yet.
:::

| System | Where secrets are |
| --- | --- |
| Linux | In GNOME Keyring, KWallet or another that has the Secret Service |
| macOS | In the Keychain |
| Windows | In files that the system encrypts for the user, in the app's folder in `AppData\Local` |

Add its Rust part to `Cargo.toml`:

```toml title="Cargo.toml"
[dependencies]
secure_store = { package = "thinpane-secure-store", path = "node_modules/@thinpane/secure-store" }
```

And to the app in `src/main.rs`:

```rust
native: &[secure_store::native],
```

Then use it in JavaScript:

```ts
import * as SecureStore from '@thinpane/secure-store';

await SecureStore.setItemAsync('token', 'abc');
console.log(await SecureStore.getItemAsync('token'));
await SecureStore.deleteItemAsync('token');
```

- `getItemAsync` gives `null` if there's nothing for the key.
- Keys can have letters without accents, digits, `.`, `-` and `_`.
- Values are kept for the `id` of your app, so changing that loses them. Other programs of the user
  can still read them, as systems don't always keep programs apart.

## When it fails

If the keyring is locked, the system asks the user to unlock it, and the app goes on meanwhile.
When something fails, the error's `code` says why:

| Code | Why |
| --- | --- |
| `ERR_SECURE_STORE_UNAVAILABLE` | There's no keyring, as on some small desktops. `isAvailableAsync` tells this too. |
| `ERR_SECURE_STORE_CANCELLED` | The user didn't unlock it. |
| `ERR_SECURE_STORE` | Anything else. |

Nothing is ever saved in a plain file instead. Without a keyring, an app can keep secrets in memory,
and have the user sign in again the next time.

## What's missing

There are no options, no biometrics, and no `getItem` and `setItem`, which would stop the app while
the user unlocks the keyring. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/secure-store#whats-different-from-expos).

[Tests](/docs/testing/#from-tests-in-rust) never use the real keyring.
