---
title: Terminals
description: Show a terminal in an app, for a shell on this computer or any other program.
---

`@thinpane/terminal` shows a terminal. It keeps the screen and its history, draws them, and turns
keys, pastes and the mouse into what programs expect:

```sh
npm install @thinpane/terminal
```

:::note
It only works on Linux so far, and is only tested on x86-64. For ARM it's built but hasn't been tried.
Apps that have it can't be built for Windows and macOS yet.
:::

The terminal itself is the one of [Ghostty](https://ghostty.org), which comes with the package.

## Connecting it

The package doesn't start programs. What they print can come from anywhere, like a process on this
computer, SSH or a server, and the app connects the two:

```tsx title="App.tsx"
import {useEffect, useState} from 'react';
import {TerminalView, useTerminal} from '@thinpane/terminal';

export default function App() {
  const [isOpen, setIsOpen] = useState(false);
  const [socket] = useState(() => {
    const socket = new WebSocket('wss://example.org/shell');
    socket.binaryType = 'arraybuffer';
    return socket;
  });
  const terminal = useTerminal({
    onData: data => socket.send(data),
    onResize: ({columns, rows}) => socket.send(JSON.stringify({columns, rows})),
  });
  useEffect(() => {
    socket.onopen = () => setIsOpen(true);
    socket.onmessage = ({data}) => terminal.write(data);
  }, [socket, terminal]);
  return isOpen && <TerminalView terminal={terminal} autoFocus style={{flex: 1}} />;
}
```

- `onData` has what the program gets: keys, pastes, the mouse, and answers to what it asked.
- `onResize` has how many columns and rows fit the view. It's called when the terminal is first shown
  too, so that's a good time to start the program.
- `write` takes text or binary data, which can be cut anywhere.

To run a shell on this computer, add some [Rust](/docs/native-code/) to the app.
[The example](https://github.com/thinpane/thinpane/tree/main/examples/terminal) has all of it.

### A lot of output

Programs can print faster than that can be processed. `write` returns a promise that resolves once it
is, so wait for it before reading on, and nothing piles up:

```ts
let output;
while ((output = await Shell.read())) {
  await terminal.write(output);
}
```

### Showing it again

A terminal goes on without a view, like in a tab that isn't shown, and nothing is drawn then. Only
show it in one view at a time, as it has the size of that one. To
show what a program printed earlier, such as before the app was restarted, use `isReplay`. Nothing in
it is answered then, as the program isn't waiting any more:

```ts
terminal.write(saved, {isReplay: true});
```

### Several viewers of one program

If several viewers show the same program, each has a terminal of its own, and all of them get the
same output. A server between them and the program then has two things to take care of:

- **Answers.** Programs ask terminals things, like where the cursor is, and every viewer's terminal
  answers. Only pass on the answers of one of them, which `isAnswer` tells from what the user does.
- **The size.** The program has one size, usually the smallest of what fits each viewer. Tell it to
  all of them, in order with the output, and limit their terminals to it. Otherwise lines wrap in the
  wrong place.

```ts
const terminal = useTerminal({
  onData: (data, {isAnswer}) => server.sendData(data, isAnswer),
  // What fits here, whatever the limit is.
  onResize: size => server.sendSize(size),
});

server.onOutput = output => terminal.write(output);
server.onSize = size => terminal.setMaxSize(size);
```

The screen is at the top left if the view has more space, and the rest has the background color.

## Looks

```tsx
<TerminalView
  terminal={terminal}
  fontFamily="JetBrains Mono"
  fontSize={13}
  lineHeight={1.1}
  colors={{background: '#1e1e2e', text: '#cdd6f4', cursor: '#f5e0dc'}}
/>
```

- All of it can change while the terminal is shown.
- The colors that are left out follow the light or dark look of the app, and programs that ask are
  told when it changes.
- `palette` has the 16 colors that programs know by number. The others are always the same.
- Boxes, blocks and the arrows of Powerline are drawn to fit, whatever the font is.
- The view has no padding. Put it in another one with the same background for that.

## Keys

While the terminal has the focus, all keys go to the program, including Tab, Escape and Ctrl+C. The
app's own shortcuts don't get them, unless they have
[`whileTyping`](/docs/keyboard-and-mouse/#while-typing):

```ts
useShortcut('Ctrl+Shift+T', openTab, {whileTyping: true});
```

Only these do something else:

| | Linux | macOS |
| --- | --- | --- |
| Copy | Ctrl+Shift+C | Command+C |
| Paste | Ctrl+Shift+V | Command+V |
| Select when the program has the mouse | Shift and drag | Shift and drag |
| Open a link | Ctrl and click | Command and click |

The wheel, the touchpad and the scrollbar scroll through the history. For keys that do, add
shortcuts:

```ts
useShortcut('Shift+PageUp', () => terminal.scrollBy(-terminal.rows), {whileTyping: true});
useShortcut('Shift+PageDown', () => terminal.scrollBy(terminal.rows), {whileTyping: true});
```

## Links

With `onLinkPress`, addresses in the text can be opened, and links that programs mark:

```tsx
<TerminalView
  terminal={terminal}
  onLinkPress={url => {
    if (/^https?:/.test(url)) {
      Linking.openURL(url);
    }
  }}
/>
```

What's in a terminal can come from anyone, such as the text of a file. Only open the kinds of
addresses that you expect.

## The clipboard

- A pasted text can't end the paste early or press keys, as control characters in it turn into
  spaces. If the program doesn't ask for pastes to be marked, each line still runs like one that's
  typed.
- Programs can never read the clipboard. With `allowClipboardWrite`, they can write to it.

## API

### useTerminal

`useTerminal(options)` returns a `Terminal` that's closed when the component goes away. Keep it in
one that stays while the view comes and goes.

| Option | Type | Default | |
| --- | --- | --- | --- |
| `onData` | `(data: Uint8Array, info: {isAnswer: boolean}) => void` | | Send it to the program. `isAnswer` is true for what the terminal sends by itself, as the program asked for it: replies, and reports of its size and of light or dark. It's false for keys, the mouse, pastes and the focus. |
| `onResize` | `(size: {columns: number, rows: number}) => void` | | What fits the view, when that changes. |
| `onTitleChange` | `(title: string) => void` | | |
| `onBell` | `() => void` | | |
| `scrollback` | `number` | `10000` | How many lines are kept above the screen. |
| `allowClipboardWrite` | `boolean` | `false` | |

The last two are only for the start.

### Terminal

`new Terminal(options)` makes one outside of components. It takes memory until it's closed.

| | |
| --- | --- |
| `columns`, `rows` | The size that it has. 80 and 24 until it's shown, unless there's a limit. |
| `write(data, {isReplay})` | Takes output, and resolves once it's processed. |
| `setMaxSize({columns, rows})` | Makes it smaller than what fits the view, if this is smaller, in each direction. `null` removes the limit. It happens in order with `write`. Until the terminal is shown, it has exactly this size. |
| `paste(text)` | Pastes like the user does. |
| `getSelection()` | The selected text, or an empty one. |
| `selectAll()`, `clearSelection()` | |
| `scrollBy(rows)` | Scrolls through the history, down or with a negative number up. |
| `scrollToEnd()` | |
| `clear()` | Removes the history, and all but the line with the cursor. If a program arranges the screen itself, that stays as it is. |
| `reset()` | Makes it as it was at first, for when a program left it in a bad state. |
| `close()` | Frees its memory. |

### TerminalView

It has the props of a `View` too, without `children`. Its `ref` has `focus()` and `blur()`.

| Prop | Type | Default | |
| --- | --- | --- | --- |
| `terminal` | `Terminal` | | |
| `fontFamily` | `string` | `'monospace'` | |
| `fontSize` | `number` | `14` | |
| `lineHeight` | `number` | `1` | As a multiple of the font's own. |
| `colors` | `TerminalColors` | | `text`, `background`, `cursor`, `cursorText`, `selection` and `palette`. |
| `autoFocus` | `boolean` | `false` | |
| `onLinkPress` | `(url: string) => void` | | Without it, there are no links. |

## What's missing

- Images, and searching in the history.
- Ligatures of programming fonts. Each letter is drawn on its own.
- Text that blinks. It's shown without blinking.
