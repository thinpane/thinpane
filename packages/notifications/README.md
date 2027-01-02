# @thinpane/notifications

Shows notifications of [Thinpane](https://github.com/thinpane/thinpane) apps on the user's desktop,
with the API of [`expo-notifications`](https://docs.expo.dev/versions/latest/sdk/notifications/).
It only works on Linux so far.

```sh
npm install @thinpane/notifications
```

Then use it:

```ts
import * as Notifications from '@thinpane/notifications';

const id = await Notifications.scheduleNotificationAsync({
  content: {title: 'Ada', body: 'Lunch?', data: {chat: 7}},
  trigger: null,
});
await Notifications.dismissNotificationAsync(id);
```

## What's different from Expo's

- `trigger` has to be `null`, which shows the notification at once.
- They're shown while the app is in front too, as the app can leave them out itself. So there's no
  `setNotificationHandler`.
- `sound` can only be `true`, `false` or `'default'`, and `image` has to start with `file://`.
- On Linux, permission is always granted, as the desktop doesn't tell if the user has turned
  notifications off.
- Values for `priority` are in `NotificationPriority`, not `AndroidNotificationPriority`.

These are missing:

- Clicks, buttons and everything else with responses or categories.
- `addNotificationReceivedListener`, as only the app itself sends notifications.
- All that's for notifications from a server, and for showing them later.
- Badges, and channels of Android.
- In `content`: `subtitle`, `badge`, `attachments`, and what's only for phones.
