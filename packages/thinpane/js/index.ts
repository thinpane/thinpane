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

  interface ViewProps {
    /**
     * Called when files are dragged onto the view from another app. It's only for views with
     * `onDrop`, and what's dragged can't be read yet.
     */
    readonly onDragEnter?: ((event: DragEvent) => unknown) | null;
    /** Called when they leave it again, or if the user cancels. After a drop it isn't. */
    readonly onDragLeave?: ((event: DragEvent) => unknown) | null;
    /** Called when files are dropped on the view. Views without it don't take any. */
    readonly onDrop?: ((event: DragEvent) => unknown) | null;
  }

  /** A folder that was dropped or pasted. */
  interface DroppedDirectory {
    readonly name: string;
    /** Its address, which ends with a slash. */
    readonly uri: string;
    /** Where it is, in the way of the system, without a slash at the end. */
    readonly path: string;
  }

  // These have the names that react-native-macos and the web have.
  type DragEvent = NativeSyntheticEvent<{
    /** Where the mouse is in the window. `pageX` and `pageY` are the same. */
    readonly clientX: number;
    readonly clientY: number;
    readonly pageX: number;
    readonly pageY: number;
    readonly dataTransfer: {
      /** Always has `Files`. */
      readonly types: readonly string[];
      /** The files that were dropped. It's empty until then, like `directories`. */
      readonly files: readonly (File & {readonly uri: string; readonly path: string})[];
      /** The folders that were dropped, which only we have. */
      readonly directories: readonly DroppedDirectory[];
    };
  }>;

  // These are like in https://github.com/react/react-native/pull/60764.
  interface TextInputProps {
    /**
     * Called when the user pastes, before the text changes. The text is always pasted too, and
     * files never are.
     */
    readonly onPaste?: ((event: TextInputPasteEvent) => unknown) | null;
    /**
     * The MIME types of the files that `onPaste` gets, like `image/png` or `image/*`. Without it,
     * it only gets text. Folders have the type `inode/directory`.
     */
    readonly acceptPasteTypes?: readonly string[] | null;
  }

  /** What was pasted, like the web's `DataTransfer`. */
  interface TextInputDataTransfer {
    /** Has `text/plain` if there's text, and `Files` if there are files or folders. */
    readonly types: readonly string[];
    /**
     * Those on the disk have a `uri` and a `path`, which only we have. An image that was copied
     * hasn't.
     */
    readonly files: readonly (File & {readonly uri?: string; readonly path?: string})[];
    /** Folders, which only we have. `acceptPasteTypes` needs `inode/directory` for them. */
    readonly directories: readonly DroppedDirectory[];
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
