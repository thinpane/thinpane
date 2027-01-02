// Notifications on the user's desktop, with the API of `expo-notifications`.

import type {EventSubscription} from 'react-native';

import Notifications from './native';
import {
  PermissionStatus,
  type Notification,
  type NotificationAction,
  type NotificationCategory,
  type NotificationContentInput,
  type NotificationPermissionsStatus,
  type NotificationRequestInput,
  type NotificationResponse,
} from './types';

export * from './types';

/** What the user clicked when it's the notification itself, and none of its buttons. */
export const DEFAULT_ACTION_IDENTIFIER = 'expo.modules.notifications.actions.DEFAULT';

let categories: NotificationCategory[] = [];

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

function toButton({identifier, buttonTitle, options}: NotificationAction) {
  return {identifier, title: buttonTitle, opensApp: options?.opensAppToForeground ?? true};
}

/** Shows a notification at once. Returns its identifier. */
export async function scheduleNotificationAsync({
  identifier = newIdentifier(),
  content,
  trigger,
}: NotificationRequestInput): Promise<string> {
  ensureValid(content, trigger);
  const {title = null, body = null, data = {}, image, sound, priority} = content;
  const {categoryIdentifier = null} = content;
  const category = categories.find(({identifier}) => identifier === categoryIdentifier);
  const notification: Notification = {
    date: Date.now(),
    request: {
      identifier,
      content: {title, body, data, image, sound, priority, categoryIdentifier},
      trigger,
    },
  };
  const buttons = (category?.actions ?? []).map(toButton);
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
      buttons,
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

/**
 * Calls the listener when the user clicks a notification or one of its buttons, which closes it.
 * Only the app's own notifications count, and only while it runs.
 */
export function addNotificationResponseReceivedListener(
  listener: (response: NotificationResponse) => void,
): EventSubscription {
  return Notifications.onResponse(([json, button]) =>
    listener({
      notification: JSON.parse(json),
      actionIdentifier: button ?? DEFAULT_ACTION_IDENTIFIER,
    }),
  );
}

/**
 * Replaces all categories, which are gone when the app closes or reloads. Notifications keep the
 * buttons they were shown with.
 */
export async function setNotificationCategoriesAsync(all: NotificationCategory[]): Promise<void> {
  if (all.some(({actions}) => actions.some(action => 'textInput' in action))) {
    throw new Error("Buttons of notifications can't ask for a text, so leave out `textInput`.");
  }
  categories = [...all];
}

export async function getNotificationCategoriesAsync(): Promise<NotificationCategory[]> {
  return [...categories];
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
