// Notifications on the user's desktop, with the API of `expo-notifications`.

import Notifications from './native';
import {
  PermissionStatus,
  type Notification,
  type NotificationContentInput,
  type NotificationPermissionsStatus,
  type NotificationRequestInput,
} from './types';

export * from './types';

/** Ends with the last call. */
let last: Promise<unknown> = Promise.resolve();

/** One after the other, so that the last one with an identifier is the one that stays. */
function run<T>(call: () => Promise<T>): Promise<T> {
  const result = last.then(call);
  last = result.catch(() => {});
  return result;
}

function newIdentifier(): string {
  const random = () => Math.random().toString(36).slice(2);
  return random() + random();
}

function ensureValid({image, sound}: NotificationContentInput, trigger: unknown) {
  if (trigger !== null) {
    throw new Error(
      'Notifications can only be shown at once, so `trigger` has to be null. Use a timer to show them later, while the app runs.',
    );
  }
  if (image != null && !/^file:\/\//i.test(image)) {
    throw new Error(`Images of notifications have to be files, but got ${image}`);
  }
  if (sound != null && typeof sound !== 'boolean' && sound !== 'default') {
    throw new Error(`Notifications can only have the sound "default", but got ${sound}`);
  }
}

function urgencyOf(priority: NotificationContentInput['priority']) {
  switch (priority) {
    case 'min':
    case 'low':
      return 'low';
    case 'max':
      return 'critical';
    default:
      return 'normal';
  }
}

/** Shows a notification at once. Returns its identifier. */
export async function scheduleNotificationAsync({
  identifier = newIdentifier(),
  content,
  trigger,
}: NotificationRequestInput): Promise<string> {
  ensureValid(content, trigger);
  const {title = null, body = null, data = {}, image, sound, priority} = content;
  const notification: Notification = {
    date: Date.now(),
    request: {
      identifier,
      content: {title, body, data, image, sound, priority},
      trigger,
    },
  };
  // Now, as the app can change its data later.
  const json = JSON.stringify(notification);
  await run(() =>
    Notifications.show({
      identifier,
      title: title ?? '',
      body: body ?? '',
      image: image ?? null,
      sound: sound == null ? null : sound !== false,
      urgency: urgencyOf(priority),
      json,
    }),
  );
  return identifier;
}

/** Does nothing if it's no longer there. */
export async function dismissNotificationAsync(identifier: string): Promise<void> {
  await run(() => Notifications.dismiss(identifier));
}

/** Only the app's own. */
export async function dismissAllNotificationsAsync(): Promise<void> {
  await run(() => Notifications.dismissAll());
}

/** Those of the app that the user can still see, with the oldest first. */
export async function getPresentedNotificationsAsync(): Promise<Notification[]> {
  const presented = await run(() => Notifications.presented());
  return presented.map(json => JSON.parse(json));
}

/** Always granted on Linux, where the desktop doesn't tell if the user has turned them off. */
export async function getPermissionsAsync(): Promise<NotificationPermissionsStatus> {
  const granted = Notifications.isSupported();
  return {
    status: granted ? PermissionStatus.GRANTED : PermissionStatus.DENIED,
    granted,
    canAskAgain: granted,
    expires: 'never',
  };
}

/** The same as `getPermissionsAsync`, as there's nothing to ask for. */
export function requestPermissionsAsync(): Promise<NotificationPermissionsStatus> {
  return getPermissionsAsync();
}
