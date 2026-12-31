// What apps have here besides React Native.

import {type ViewStyle as Style} from 'react-native';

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
}

export {SelectionArea, SelectionItem} from './selection';
export {useShortcut, type ShortcutOptions} from './shortcuts';
export {system, type System} from './system';
export {useCloseRequest, useWindow, useWindowTitle, Window, WindowDragArea} from './window';
