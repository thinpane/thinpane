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

## What's missing

The app can't know yet when the user clicks a notification, and there are no buttons. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/notifications#whats-different-from-expos).

[Tests](/docs/testing/#from-tests-in-rust) never show notifications on the real desktop, and can check
them.
