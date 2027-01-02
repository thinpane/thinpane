---
title: Notifications
description: Show notifications on the user's desktop, with the API of expo-notifications.
---

`@thinpane/notifications` shows notifications on the user's desktop. It has the API of
[`expo-notifications`](https://docs.expo.dev/versions/latest/sdk/notifications/), in a package of its
own:

```sh
npm install @thinpane/notifications
```

:::note
It only works on Linux so far. On Windows and macOS, `getPermissionsAsync` says `denied`, and showing
a notification fails.
:::

Then use it:

```ts
import * as Notifications from '@thinpane/notifications';

const id = await Notifications.scheduleNotificationAsync({
  content: {title: 'Ada', body: 'Lunch?', data: {chat: 7}},
  trigger: null,
});

// When it no longer matters.
await Notifications.dismissNotificationAsync(id);
```

`trigger` has to be `null`, which shows it at once. To show one later, use a timer, which only works
while the app runs.

## What's in one

All of it is optional:

| `content` | |
| --- | --- |
| `title`, `body` | Plain text |
| `data` | Anything that works as JSON, for the app itself |
| `image` | The address of a file, which starts with `file://` |
| `sound` | `true` asks for the desktop's sound, and `false` for none. Otherwise the desktop decides. |
| `categoryIdentifier` | Which [buttons](#buttons) it has |
| `priority` | `min`, `low`, `default`, `high` or `max`. Most desktops keep `max` on the screen until the user has seen it. |

Desktops differ in what they show, and the user can turn notifications off, which the app can't know.
They show the app's icon once the app is in the menu of apps, where
[AppImages](/docs/packaging/#where-it-runs) don't add themselves, and not while you develop.

## Replacing them

A notification takes the place of the one with the same `identifier`:

```ts
await Notifications.scheduleNotificationAsync({
  identifier: 'chat-7',
  content: {title: 'Ada', body: '2 new messages'},
  trigger: null,
});
```

`getPresentedNotificationsAsync` gives those that are still there, and
`dismissAllNotificationsAsync` removes them all.

## When the user clicks one

The notification closes, the window that was used last comes to the front, and the app hears of it:

```ts
useEffect(() => {
  const subscription = Notifications.addNotificationResponseReceivedListener(({notification}) => {
    openChat(notification.request.content.data.chat);
  });
  return () => subscription.remove();
}, []);
```

This only works while the app runs. When it closes, some desktops remove its notifications.

## Buttons

Set all the kinds of buttons that the app has when it starts, and say in `categoryIdentifier` which
ones a notification gets:

```ts
await Notifications.setNotificationCategoriesAsync([
  {
    identifier: 'message',
    actions: [
      {identifier: 'reply', buttonTitle: 'Reply'},
      {identifier: 'read', buttonTitle: 'Mark as read', options: {opensAppToForeground: false}},
    ],
  },
]);
await Notifications.scheduleNotificationAsync({
  content: {title: 'Ada', body: 'Lunch?', categoryIdentifier: 'message'},
  trigger: null,
});
```

The listener gets the button's `identifier` as `actionIdentifier`. For a click elsewhere, that's
`Notifications.DEFAULT_ACTION_IDENTIFIER`. With `opensAppToForeground: false`, the window stays where
it is. Most desktops have room for two or three buttons.

## What's missing

Buttons can't ask for a text, and a click can't start the app. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/notifications#whats-different-from-expos).

[Tests](/docs/testing/#from-tests-in-rust) never show notifications on the real desktop, and can check
them.
