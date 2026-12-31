// Copying and pasting, with the API of `expo-clipboard`.
//
// When something fails, the error's `code` is `ERR_COPY_FAILURE` or `ERR_PASTE_FAILURE`.

import Clipboard from './native';

export enum StringFormat {
  PLAIN_TEXT = 'plainText',
  HTML = 'html',
}

export interface GetStringOptions {
  /** Plain text if it's left out. What was copied is converted if it's only there as the other. */
  preferredFormat?: StringFormat;
}

export interface SetStringOptions {
  /** Plain text if it's left out. HTML is copied as plain text too, for apps that only want that. */
  inputFormat?: StringFormat;
  /** Does nothing here. */
  android?: {isSensitive?: boolean};
  /** Does nothing here. */
  ios?: {localOnly?: boolean; expiresAt?: Date};
}

/** Ends with the last copy. */
let lastCopy: Promise<unknown> = Promise.resolve();

/** One after the other, so that what's copied last is what stays. */
async function copy(call: () => Promise<void>): Promise<void> {
  const copied = lastCopy.then(call);
  lastCopy = copied.catch(() => {});
  try {
    await copied;
  } catch (error) {
    throw Object.assign(error as Error, {code: 'ERR_COPY_FAILURE'});
  }
}

/** Sees what was copied before, even without waiting for that. */
async function paste<T>(call: () => Promise<T>): Promise<T> {
  await lastCopy;
  try {
    return await call();
  } catch (error) {
    throw Object.assign(error as Error, {code: 'ERR_PASTE_FAILURE'});
  }
}

/** Empty if no text was copied. */
export function getStringAsync({preferredFormat}: GetStringOptions = {}): Promise<string> {
  return paste(() =>
    preferredFormat === StringFormat.HTML ? Clipboard.getHtml() : Clipboard.getText(),
  );
}

/** Always `true`, as it throws if it fails. */
export async function setStringAsync(
  text: string,
  {inputFormat}: SetStringOptions = {},
): Promise<boolean> {
  await copy(() =>
    inputFormat === StringFormat.HTML ? Clipboard.setHtml(text) : Clipboard.setText(text),
  );
  return true;
}

/** Whether text was copied, plain or as HTML. */
export function hasStringAsync(): Promise<boolean> {
  return paste(() => Clipboard.hasText());
}
