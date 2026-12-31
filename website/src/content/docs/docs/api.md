---
title: API
description: Everything that the thinpane package has.
---

This is all that you import from `thinpane`. The rest is React Native's, which has
[its own reference](https://reactnative.dev/docs/components-and-apis), with
[some differences](/docs/differences/) here.

The hooks are about the window that the component is in.

## Components

### SelectionArea

A view in which the mouse can select across several `Text`s that are `selectable`. It takes the
props of `View`. [How to use it](/docs/keyboard-and-mouse/#selecting-text)

For a list that only mounts some of its rows, like `FlatList`, it needs all of these too:

| Prop | Type | |
| --- | --- | --- |
| `data` | `readonly Item[]` | All rows, from top to bottom. |
| `keyExtractor` | `(item: Item, index: number) => string` | The `id` of an item's `SelectionItem`. |
| `getItemText` | `(item: Item, index: number) => string \| null` | What's copied for a row between the first and the last one. With `null`, it's left out. |

### SelectionItem

A row of a list in a `SelectionArea` that has `data`. It takes the props of `View`, and `id`, which
is what `keyExtractor` returns for the item.
[How to use it](/docs/keyboard-and-mouse/#selecting-in-lists)

### Window

Another window of the app, which is open for as long as this is mounted.
[How to use it](/docs/windows/#several-windows)

| Prop | Type | Default | |
| --- | --- | --- | --- |
| `title` | `string \| null` | `null` | Without one, it has the main window's first title. |
| `width` | `number` | `800` | In logical pixels and without the system's title bar, like the other sizes. |
| `height` | `number` | `600` | |
| `minWidth` | `number` | `0` | How small the user can make it. |
| `minHeight` | `number` | `0` | |
| `titleBar` | `'system' \| 'custom'` | `'system'` | With `custom`, the system draws none. |
| `onRequestClose` | `() => void` | | Called when the user closes it. It stays open until it isn't mounted any more. |
| `children` | `ReactNode` | | |

Only `title`, `onRequestClose` and `children` can change while it's open.

### WindowDragArea

A view that moves its window when it's dragged with the mouse, like a title bar. It takes the
props of `View`. [How to use it](/docs/windows/#your-own-title-bar)

## Hooks

### useWindow

```ts
function useWindow(): {
  isMaximized: boolean;
  isFullScreen: boolean;
  titleBarInsets: {left: number; right: number};
  titleBarButtons: {left: Side; right: Side};
  close: () => void;
  minimize: () => void;
  setMaximized: (isMaximized: boolean) => void;
  setFullScreen: (isFullScreen: boolean) => void;
};

type Side = readonly ('minimize' | 'maximize' | 'close')[];
```

How the window is shown, and functions that change it. The component renders again when any of it
changes. [How to use it](/docs/windows/#size-and-state)

- `titleBarInsets` is the space that the system's buttons take in a custom title bar, on macOS.
  It's 0 on other systems, and in full screen.
- `titleBarButtons` has the buttons that a custom title bar should have on each side, from left to
  right. There are none on macOS.
- `close` doesn't call the function of `useCloseRequest`. In the main window it ends the app, and
  in a `Window` it calls `onRequestClose`.

### useWindowTitle

```ts
function useWindowTitle(title?: string | null): void;
```

Gives the window a title. Without one, the window has the title it opened with, or the one of its
`Window`. If several components set one, the last to do so wins.
[How to use it](/docs/windows/#title)

### useCloseRequest

```ts
function useCloseRequest(handler?: (() => void) | null): void;
```

Calls a function when the user closes the window, instead of closing it or calling the
`onRequestClose` of its `Window`. If several components have one, only the last to ask is called.
[How to use it](/docs/windows/#closing)

If the app doesn't answer for two seconds, the user can close the main window without it.

### useShortcut

```ts
function useShortcut(
  keys: string,
  handler?: (() => void) | null,
  options?: {whileTyping?: boolean; repeats?: boolean},
): void;
```

Calls a function when keys like `Mod+Shift+K` are pressed in the window. Without a function, the
keys do what they would otherwise. Names that don't exist throw.

- `whileTyping`: also get keys that a `TextInput` with the focus would use, like the arrows, Enter
  or letters. Without it, they go to the text.
- `repeats`: call the function again and again while the keys are held. Without it, holding them
  calls it once.

[Which keys there are](/docs/keyboard-and-mouse/#shortcuts)

## Constants

### system

```ts
const system: 'linux' | 'macos' | 'windows';
```

The system that the app runs on, as [`Platform.OS`](/docs/differences/#platform) is `thinpane` on
all of them. For example, to show the keys of a shortcut:

```tsx
<Text>{system === 'macos' ? '⌘K' : 'Ctrl+K'}</Text>
```

## Styles

### backdropFilter

Changes what's behind the view, with the same values as React Native's `filter`, like
`blur(16px)`. Inside a view that is half-transparent or has a `filter`, it only changes what's in
that view too.

TypeScript knows this style once `thinpane` is imported anywhere in the app.

### cursor

What the mouse looks like over a view, or over a `Text` inside another. It takes the names that
CSS has, where React Native's types only know `auto` and `pointer`.

TypeScript knows the others once `thinpane` is imported anywhere in the app.
