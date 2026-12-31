# @thinpane/secure-store

Keeps secrets of [Thinpane](https://github.com/thinpane/thinpane) apps in the system's keyring,
with the API of [`expo-secure-store`](https://docs.expo.dev/versions/latest/sdk/securestore/):

- On Linux, that's GNOME Keyring, KWallet or another that has the Secret Service.
- On macOS, it's the Keychain. This has never been tried.
- On Windows, they're in files that the system encrypts for the user. This hasn't been tried yet.

```sh
npm install @thinpane/secure-store
```

Add it to `Cargo.toml`:

```toml
[dependencies]
secure_store = { package = "thinpane-secure-store", path = "node_modules/@thinpane/secure-store" }
```

And to `src/main.rs`:

```rust
native: &[secure_store::native],
```

Then use it in JavaScript:

```ts
import * as SecureStore from '@thinpane/secure-store';

await SecureStore.setItemAsync('token', token);
console.log(await SecureStore.getItemAsync('token'));
await SecureStore.deleteItemAsync('token');
```

## What's different from Expo's

- Errors have a `code`:
  - `ERR_SECURE_STORE_UNAVAILABLE`: there's no keyring. Nothing is saved anywhere else instead.
  - `ERR_SECURE_STORE_CANCELLED`: the user didn't unlock it.
  - `ERR_SECURE_STORE`: anything else.
- `isAvailableAsync` tells whether there's a keyring.
- Values are kept for the app's `id`. Other programs of the user can still read them, as
  systems don't always keep programs apart.

These are missing:

- `getItem` and `setItem`, which would stop the app for as long as the user takes to unlock the
  keyring.
- All options: `keychainService`, `keychainAccessible`, `accessGroup`, `requireAuthentication`,
  `requireConfirmation` and `authenticationPrompt`. With them, the constants like `WHEN_UNLOCKED`.
- `canUseBiometricAuthentication` and `canUseDeviceCredentialsAuthentication`.
