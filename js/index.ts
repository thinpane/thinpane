// What apps have here besides React Native.

import {type NativeSyntheticEvent, type ViewStyle as Style} from 'react-native';

declare global {
  // These are like in https://github.com/react/react-native/pull/60980.
  interface Blob {
    arrayBuffer(): Promise<ArrayBuffer>;
    bytes(): Promise<Uint8Array>;
    text(): Promise<string>;
  }
}

declare module 'react-native' {
  interface ViewStyle {
    /**
     * Changes what's behind the view, with the same values as `filter`, like `blur(16px)`. In a
     * half-transparent view or one with a `filter`, that's only what's in there too.
     */
    readonly backdropFilter?: Style['filter'];
    /** What the mouse looks like over the view. */
    // React Native's C++ takes all of these, but its types only have two. This replaces them,
    // which TypeScript only allows with `skipLibCheck`, until they're in React Native:
    // https://github.com/react-native-community/discussions-and-proposals/issues/1049
    readonly cursor?:
      | 'auto'
      | 'alias'
      | 'all-scroll'
      | 'cell'
      | 'col-resize'
      | 'context-menu'
      | 'copy'
      | 'crosshair'
      | 'default'
      | 'e-resize'
      | 'ew-resize'
      | 'grab'
      | 'grabbing'
      | 'help'
      | 'move'
      | 'n-resize'
      | 'ne-resize'
      | 'nesw-resize'
      | 'no-drop'
      | 'none'
      | 'not-allowed'
      | 'ns-resize'
      | 'nw-resize'
      | 'nwse-resize'
      | 'pointer'
      | 'progress'
      | 'row-resize'
      | 's-resize'
      | 'se-resize'
      | 'sw-resize'
      | 'text'
      | 'w-resize'
      | 'wait'
      | 'zoom-in'
      | 'zoom-out';
  }

  // These are like in https://github.com/react/react-native/pull/60764.
  interface TextInputProps {
    /**
     * Called when the user pastes, before the text changes. The text is always pasted too, and
     * files never are.
     */
    readonly onPaste?: ((event: TextInputPasteEvent) => unknown) | null;
    /**
     * The MIME types of the files that `onPaste` gets, like `image/png` or `image/*`. Without it,
     * it only gets text.
     */
    readonly acceptPasteTypes?: readonly string[] | null;
  }

  /** What was pasted, like the web's `DataTransfer`. */
  interface TextInputDataTransfer {
    /** Has `text/plain` if there's text, and `Files` if there are files. */
    readonly types: readonly string[];
    readonly files: readonly File[];
    /** Only for `text/plain`. It's empty for the others, and if there's no text. */
    getData(format: string): string;
  }

  type TextInputPasteEvent = NativeSyntheticEvent<{
    readonly clipboardData: TextInputDataTransfer;
  }>;
}

export {SelectionArea, SelectionItem} from './selection';
export {useShortcut, type ShortcutOptions} from './shortcuts';
export {system, type System} from './system';
export {useCloseRequest, useWindow, useWindowTitle, Window, WindowDragArea} from './window';
