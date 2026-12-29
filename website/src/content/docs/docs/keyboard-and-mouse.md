---
title: Keyboard and mouse
description: Shortcuts, key events, focus, hovering, cursors, right clicks and selecting text.
---

## Shortcuts

`useShortcut` calls a function when keys are pressed in the component's window, whatever has the
focus:

```tsx title="App.tsx"
import {useState} from 'react';
import {Text, View} from 'react-native';
import {useShortcut} from 'thinpane';

export default function App() {
  const [isOpen, setIsOpen] = useState(false);
  useShortcut('Mod+K', () => setIsOpen(true));
  useShortcut('Escape', isOpen ? () => setIsOpen(false) : null);
  return (
    <View style={{padding: 20}}>
      <Text>{isOpen ? 'Search is open' : 'Press Ctrl+K or Command+K'}</Text>
    </View>
  );
}
```

- `Mod` is Command on macOS and Ctrl elsewhere. There are `Ctrl`, `Alt`, `Shift` and `Meta` too.
- Letters and digits can have any of them, like `Mod+Shift+K`.
- Other characters are written as they're typed, so `?` and not `Shift+/`.
- The other keys are `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `Backspace`, `Delete`,
  `End`, `Enter`, `Escape`, `Home`, `Insert`, `PageDown`, `PageUp`, `Space`, `Tab`, and `F1` to
  `F12`.
- With `null`, the keys do what they would without the shortcut.
- If several components want the same keys, the last one to ask gets them.
- While the user types in a `TextInput`, keys without Ctrl, Alt or Meta go to the text. `Escape`
  still works.

## Keys

The view that has the focus gets React Native's `onKeyDown` and `onKeyUp`, and so do the views
around it. `key` and `code` have the same names as on the web.

```tsx
<Pressable onKeyDown={event => console.log(event.nativeEvent.key)} />
```

## Focus

Tab and Shift+Tab move the focus, and Enter or Space press what has it. `Pressable`, buttons and
fields can have it. For other views, set `tabIndex={0}`. Views have `onFocus`, `onBlur` and, with
a ref, `focus()`.

An outline shows where the focus is, but only when the keyboard moved it.

Without anything else to do, the arrows, Page Up, Page Down, Home, End and Space scroll.

## Mouse

- `Pressable` has `onHoverIn` and `onHoverOut`. All views have `onPointerEnter`,
  `onPointerLeave` and the other pointer events.
- `onPress` is only for the left button. For the right one, use `onPointerDown`:

```tsx title="App.tsx"
import {useState} from 'react';
import {Pressable, Text} from 'react-native';

export default function App() {
  const [isHovered, setIsHovered] = useState(false);
  const [clicks, setClicks] = useState('none yet');
  return (
    <Pressable
      onHoverIn={() => setIsHovered(true)}
      onHoverOut={() => setIsHovered(false)}
      onPress={() => setClicks('left')}
      onPointerDown={event => {
        if (event.nativeEvent.button === 2) {
          setClicks('right');
        }
      }}
      style={{
        flex: 1,
        padding: 20,
        cursor: 'pointer',
        backgroundColor: isHovered ? 'gold' : 'white',
      }}>
      <Text>Last click: {clicks}</Text>
    </Pressable>
  );
}
```

The `cursor` style takes the names that CSS has, like `text`, `grab` or `ew-resize`. React
Native's types only know `auto` and `pointer`, so TypeScript needs a cast for the others.

Text fields and `selectable` text have a menu for the right button already.
`contextMenuHidden` turns off the one of a field.

## Selecting text

As in React Native, a `Text` with `selectable` can be selected and copied, by itself. To select
across several, like the paragraphs of a page, put them in a `SelectionArea`:

```tsx title="App.tsx"
import {Text, View} from 'react-native';
import {SelectionArea} from 'thinpane';

const LINES = ['const a = 1;', 'const b = 2;', 'console.log(a + b);'];

export default function App() {
  return (
    <SelectionArea style={{padding: 20}}>
      {LINES.map((line, index) => (
        <View key={index} style={{flexDirection: 'row', gap: 10}}>
          <Text style={{color: 'gray'}}>{index + 1}</Text>
          <Text selectable>{line}</Text>
        </View>
      ))}
    </SelectionArea>
  );
}
```

- Text without `selectable` is neither selected nor copied, like the numbers here.
- The selection stays in the area, so two next to each other don't mix.
- Dragging can also start next to text, but not on a button or something else that can have the
  focus.
- Shift with a click or the arrows extends the selection, and Ctrl+A or Command+A selects all of
  the area.
- Views scroll while the mouse is held past their edge.
- There's a line break between copied texts, or a tab if they're side by side.
- Rows of a list that aren't mounted can't be selected. The selection ends when the row it starts
  or ends in is removed.
