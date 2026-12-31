// Secrets in the system's keyring, with the API of `expo-secure-store`.
//
// When something fails, the error's `code` is `ERR_SECURE_STORE_UNAVAILABLE` if there's no
// keyring, `ERR_SECURE_STORE_CANCELLED` if the user didn't unlock it, or else `ERR_SECURE_STORE`.

import SecureStore, {type Outcome} from './native';

/** Ends with the last call. */
let last: Promise<unknown> = Promise.resolve();

/** One after the other, so that the last value that's set is the one that stays. */
async function run<T>(call: () => Promise<Outcome<T>>): Promise<T | null> {
  const outcome = last.then(call);
  last = outcome.catch(() => {});
  const {value, error} = await outcome;
  if (error) {
    throw Object.assign(new Error(error.message), {code: error.code});
  }
  return value;
}

// The same messages as Expo's.
function ensureValidKey(key: string) {
  if (typeof key !== 'string' || !/^[\w.-]+$/.test(key)) {
    throw new Error(
      'Invalid key provided to SecureStore. Keys must not be empty and contain only alphanumeric characters, ".", "-", and "_".',
    );
  }
}

/** Whether there's a keyring. It may still be locked. */
export function isAvailableAsync(): Promise<boolean> {
  return SecureStore.isAvailable();
}

/** `null` if there's no value for the key. The system may ask the user to unlock the keyring. */
export async function getItemAsync(key: string): Promise<string | null> {
  ensureValidKey(key);
  return run(() => SecureStore.get(key));
}

/** Replaces the value that's there. The system may ask the user to unlock the keyring. */
export async function setItemAsync(key: string, value: string): Promise<void> {
  ensureValidKey(key);
  if (typeof value !== 'string') {
    throw new Error(
      'Invalid value provided to SecureStore. Values must be strings; consider JSON-encoding your values if they are serializable.',
    );
  }
  await run(() => SecureStore.set(key, value));
}

/** Does nothing if there's no value for the key. */
export async function deleteItemAsync(key: string): Promise<void> {
  ensureValidKey(key);
  await run(() => SecureStore.delete(key));
}
