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
- Holding the keys calls the function once. With `{repeats: true}` it's called again and again.

### While typing

While a `TextInput` has the focus, the keys it uses go to the text, like letters, the arrows and
Enter. `Escape`, `Tab` and keys with Ctrl, Alt or Meta still reach shortcuts. To get the others
too, use `whileTyping`. Here the arrows and Enter belong to a menu while there's one:

```tsx title="App.tsx"
import {useState} from 'react';
import {Text, TextInput, View} from 'react-native';
import {useShortcut} from 'thinpane';

const NAMES = ['Ada', 'Alan', 'Grace'];

export default function App() {
  const [text, setText] = useState('');
  const [picked, setPicked] = useState(0);
  const isOpen = text.startsWith('@');
  const move = (by: number) =>
    setPicked(old => Math.min(Math.max(old + by, 0), NAMES.length - 1));
  const arrows = {whileTyping: true, repeats: true};
  useShortcut('ArrowDown', isOpen ? () => move(1) : null, arrows);
  useShortcut('ArrowUp', isOpen ? () => move(-1) : null, arrows);
  useShortcut('Enter', isOpen ? () => setText(NAMES[picked]) : null, {whileTyping: true});
  return (
    <View style={{padding: 20}}>
      <TextInput placeholder="Type @" value={text} onChangeText={setText} />
      {isOpen &&
        NAMES.map((name, index) => (
          <Text key={name} style={{backgroundColor: index === picked ? 'gold' : 'white'}}>
            {name}
          </Text>
        ))}
    </View>
  );
}
```

Shortcuts are for the whole window. If it has other fields, only pass a function while the right
one has the focus.

## Keys

The view that has the focus gets React Native's `onKeyDown` and `onKeyUp`, and so do the views
around it. `key` and `code` have the same names as on the web.

```tsx
<Pressable onKeyDown={event => console.log(event.nativeEvent.key)} />
```

They only hear of keys, which still do what they usually do, like moving the cursor of a
`TextInput`. To use a key for something else, make it a [shortcut](#while-typing). The view
doesn't hear of those.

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
- The selection ends when the text it starts or ends in is removed.

### Selecting in lists

`FlatList` and others only mount the rows around those in view, so the text of the others has to
come from your data. Give the data to the `SelectionArea`, and put each row in a `SelectionItem`:

```tsx title="App.tsx"
import {FlatList, Text} from 'react-native';
import {SelectionArea, SelectionItem} from 'thinpane';

interface Line {
  id: string;
  text: string;
}

const LINES: Line[] = Array.from({length: 10000}, (_, index) => ({
  id: `line-${index}`,
  text: `This is line ${index + 1}`,
}));

const keyOf = (line: Line) => line.id;
const textOf = (line: Line) => line.text;

export default function App() {
  return (
    <SelectionArea
      data={LINES}
      keyExtractor={keyOf}
      getItemText={textOf}
      style={{flex: 1}}>
      <FlatList
        data={LINES}
        keyExtractor={keyOf}
        renderItem={({item}) => (
          <SelectionItem id={item.id}>
            <Text selectable>{item.text}</Text>
          </SelectionItem>
        )}
      />
    </SelectionArea>
  );
}
```

- The first and the last row are copied as they're selected, and those between them as
  `getItemText` says. If it returns `null`, like for a header, the row is left out.
- Rows are known by their keys, so others can be added or removed while something is selected. The
  selection ends when the row it starts or ends in isn't in the data any more.
- The data is in the order that rows are read, from top to bottom. For an `inverted` list, that's
  the other way around than the list's own.
- It works with other lists too, also if they reuse the views of rows, like LegendList with
  `recycleItems`.
- Only text in a `SelectionItem` is selected together. Other `selectable` text, like in the list's
  header, is selected by itself.
