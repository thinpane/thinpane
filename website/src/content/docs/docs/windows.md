---
title: Windows
description: Titles, closing, full screen, several windows and custom title bars.
---

Everything here is imported from `thinpane`, and is about the window that the component is in.

## Title

```tsx title="App.tsx"
import {useState} from 'react';
import {Button, View} from 'react-native';
import {useWindowTitle} from 'thinpane';

export default function App() {
  const [unread, setUnread] = useState(0);
  useWindowTitle(unread > 0 ? `Chats (${unread})` : 'Chats');
  return (
    <View style={{padding: 20}}>
      <Button title="New message" onPress={() => setUnread(unread + 1)} />
    </View>
  );
}
```

If several components set a title, the last one to do so wins. With `null`, the window has the
title it opened with.

## Closing

`useCloseRequest` calls a function when the user closes the window, instead of closing it. With
`null`, the window just closes.

```tsx title="App.tsx"
import {useState} from 'react';
import {Alert, TextInput} from 'react-native';
import {useCloseRequest, useWindow} from 'thinpane';

export default function App() {
  const [text, setText] = useState('');
  const {close} = useWindow();

  const ask = () =>
    Alert.alert('Close without saving?', undefined, [
      {text: 'Cancel', style: 'cancel'},
      {text: 'Close', style: 'destructive', onPress: close},
    ]);
  useCloseRequest(text ? ask : null);

  return (
    <TextInput
      multiline
      autoFocus
      value={text}
      onChangeText={setText}
      style={{flex: 1}}
    />
  );
}
```

To save without asking, listen for `AppState` becoming `background`. The window closes right
away, and the app has a few seconds to finish.

## Size and state

`useWindow` says how the window is shown, and changes it:

| Name | What it is |
| --- | --- |
| `isMaximized`, `isFullScreen` | Whether it is. The user can change both. |
| `setMaximized`, `setFullScreen` | Take `true` or `false`. |
| `minimize` | Hides the window in the taskbar or dock. |
| `close` | Closes it without asking first. |
| `titleBarButtons`, `titleBarInsets` | For [title bars of your own](#your-own-title-bar). |

For the size, use React Native's `useWindowDimensions`.

## Several windows

A `Window` is open for as long as it's mounted. What's in it is part of the same React tree, so
it shares state and contexts with the rest of the app.

```tsx title="App.tsx"
import {useState} from 'react';
import {Button, Switch, View} from 'react-native';
import {Window} from 'thinpane';

export default function App() {
  const [isOpen, setIsOpen] = useState(false);
  const [isLoud, setIsLoud] = useState(false);
  const backgroundColor = isLoud ? 'gold' : 'white';
  return (
    <View style={{flex: 1, padding: 20, backgroundColor}}>
      <Button title="Settings" onPress={() => setIsOpen(true)} />
      {isOpen && (
        <Window
          title="Settings"
          width={360}
          height={240}
          onRequestClose={() => setIsOpen(false)}>
          <View style={{padding: 20}}>
            <Switch value={isLoud} onValueChange={setIsLoud} />
          </View>
        </Window>
      )}
    </View>
  );
}
```

`onRequestClose` is called when the user closes the window. It stays open until you stop
rendering it. `title` can change while it's open. `width`, `height`, `minWidth`, `minHeight` and
`titleBar` only count when it opens.

The app ends with its main window, even if others are open.

## Your own title bar

Set `title_bar: thinpane::TitleBar::Custom` in `src/main.rs`, or `titleBar="custom"` on a `Window`. The
system then draws none, and a `WindowDragArea` takes its place. Dragging it moves the window, a
double click maximizes it, and a right click opens the system's menu on Wayland and Windows.
Buttons in it still work.

```tsx title="App.tsx"
import {Pressable, Text, View} from 'react-native';
import {useWindow, WindowDragArea} from 'thinpane';

const SYMBOLS = {minimize: '–', maximize: '□', close: '×'};

function TitleBar() {
  const {titleBarButtons, titleBarInsets, ...window} = useWindow();
  const actions = {
    minimize: window.minimize,
    maximize: () => window.setMaximized(!window.isMaximized),
    close: window.close,
  };
  const show = (names: typeof titleBarButtons.left) =>
    names.map(name => (
      <Pressable
        key={name}
        aria-label={name}
        onPress={actions[name]}
        style={{width: 40, alignItems: 'center'}}>
        <Text>{SYMBOLS[name]}</Text>
      </Pressable>
    ));
  return (
    <WindowDragArea
      style={{
        height: 40,
        flexDirection: 'row',
        alignItems: 'center',
        paddingLeft: titleBarInsets.left,
        paddingRight: titleBarInsets.right,
        backgroundColor: '#eeeeee',
      }}>
      {show(titleBarButtons.left)}
      <Text style={{flex: 1, textAlign: 'center'}}>My app</Text>
      {show(titleBarButtons.right)}
    </WindowDragArea>
  );
}

export default function App() {
  return (
    <View style={{flex: 1, backgroundColor: 'white'}}>
      <TitleBar />
    </View>
  );
}
```

- `titleBarButtons` has the buttons for each side, from left to right. On GNOME the user chooses
  them. Elsewhere all three are on the right.
- On macOS there are none, as the system's own buttons stay on top of your title bar.
  `titleBarInsets` is the space they need, and 0 on other systems.
