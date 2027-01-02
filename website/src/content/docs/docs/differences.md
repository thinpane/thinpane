---
title: Differences from React Native
description: What works in another way than on phones, or doesn't work yet.
---

Thinpane runs React Native 0.89 with its own C++, so most of it works as on phones. This is
what doesn't.

## Platform

- `Platform.OS` is `thinpane` on every system. To know which one it is, use
  [`system`](/docs/api/#system). There's no `Platform.Version`.
- `Platform.isTesting` is `true` in development while [`thinpane drive`](/docs/testing/) uses the app.
- `Platform.select` takes `thinpane`, or else `native`, or else `default`.
- React Native's types don't know `thinpane`, so TypeScript needs a cast for both.
- Files can end in `.thinpane.tsx` or `.native.tsx`. Those for `.ios`, `.android`, `.windows` and
  `.macos` aren't used.

## Libraries

Libraries that are only JavaScript mostly work. Those with native code of their own don't, except
for:

- `react-native-safe-area-context`, with nothing to install besides it.
- `react-native-svg`, with [`@thinpane/svg`](/docs/svg/).

Some packages have the same API as Expo's:

- [`@thinpane/clipboard`](/docs/clipboard/) instead of `expo-clipboard`.
- [`@thinpane/file-system`](/docs/files/) instead of `expo-file-system`.
- [`@thinpane/notifications`](/docs/notifications/) instead of `expo-notifications`.
- [`@thinpane/secure-store`](/docs/secrets/) instead of `expo-secure-store`.
- [`@thinpane/sqlite`](/docs/databases/) instead of `expo-sqlite`.

[`@thinpane/terminal`](/docs/terminals/) shows terminals, with an API of its own.

A native component that isn't there is shown as a plain view, and the terminal says so. A native
module that isn't there makes `getEnforcing` throw, often when the library is imported.

## Components

### Text

- `selectable` text is selected with the mouse, a part of it or all. That's in one `Text` at a time,
  unless they're in a [`SelectionArea`](/docs/keyboard-and-mouse/#selecting-text). Lists need
  [a bit more](/docs/keyboard-and-mouse/#selecting-in-lists).
- If the mouse is let go outside of a nested `Text`, its `onPress` still runs.
- Text follows the size that the user set in the system on GNOME and Windows, but not on macOS.

### View

- [`onDrop`](/docs/files/#dropping-files) takes files from other apps, with `onDragEnter` and
  `onDragLeave`. React Native doesn't have these.

### TextInput

- With `multiline`, Enter makes a new line. With `submitBehavior="submit"` it submits, and
  Shift+Enter makes the new line.
- There's no spell checking or completion, and `autoCorrect`, `autoCapitalize`, `autoComplete`,
  `keyboardType`, `inputMode` and `returnKeyType` do nothing.
- `onPaste` tells what the user pastes, also
  [images and files](/docs/clipboard/#pasting-in-a-text-field).

### Image

- PNG, JPEG, WebP, GIF, BMP and ICO work. Only the first frame of an animation is shown.
- `capInsets` does nothing.

### ScrollView and lists

- Dragging with the mouse doesn't scroll. Wheels, touchpads, fingers, keys and scrollbars do.
- There's no bouncing at the ends and no zooming. `contentInset` does nothing.
- `RefreshControl` is pulled with fingers, on a touchpad or a touchscreen. With only a mouse there
  has to be another way to refresh, like a button.

### Modal, Alert and controls

- A `Modal` covers its own window, and Escape calls its `onRequestClose`. For something in a
  window of its own, there's [`Window`](/docs/windows/#several-windows).
- Alerts are drawn in the app. They can have any number of buttons, and `Alert.prompt` works too.
- `Button`, `Switch` and `ActivityIndicator` look the same on every system.
- `DrawerLayoutAndroid`, `ProgressBarAndroid` and `InputAccessoryView` are only plain views.

## Styles

- `elevation` and `borderCurve` do nothing. Use `boxShadow`, or `shadowColor` and the others, for
  shadows.
- `cursor` takes all the names that CSS has.
- `backdropFilter` changes what's behind a view, with the same values as `filter`:

```tsx
<View
  style={{backgroundColor: '#ffffff80', backdropFilter: 'blur(16px)'}}
/>
```

- `PlatformColor` only has `AccentColor`, and `AccentColorText` for text on it. Give it a fallback
  for other names.

## APIs

| API | Here |
| --- | --- |
| `AppState` | Becomes `background` when the app closes, with a few seconds left to finish something. On Wayland, minimizing the window doesn't change it. It's never `inactive`. |
| `BackHandler` | `exitApp()` closes the app. There's no back button, so `hardwareBackPress` never comes. |
| `Dimensions` | `window` is the main window. `useWindowDimensions` is the one that the component is in. |
| `Linking` | Opens links, but never files. Links can't open your app yet. `canOpenURL` only knows web links on Windows and macOS. |
| `Clipboard` | React Native deprecated it, but it works, for text. There's more in [`@thinpane/clipboard`](/docs/clipboard/). |
| `fetch` | Cookies are forgotten when the app ends. |
| `Keyboard` | Its events never come. |
| `Share` | Fails with "Unsupported platform". |
| `ActionSheetIOS` | Throws. |
| `PermissionsAndroid`, `ToastAndroid`, `Settings` | Do nothing but warn. |
| `StatusBar`, `Vibration` | Do nothing. |

## Development

There's no developer menu or element inspector. In the terminal, `r` reloads the app and `j` opens
React Native DevTools. Errors are shown in the window, as on phones.
