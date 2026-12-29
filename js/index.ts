// What apps have here besides React Native.

import {type ViewStyle as Style} from 'react-native';

declare module 'react-native' {
  interface ViewStyle {
    /**
     * Changes what's behind the view, with the same values as `filter`, like `blur(16px)`. In a
     * half-transparent view or one with a `filter`, that's only what's in there too.
     */
    readonly backdropFilter?: Style['filter'];
  }
}

export {SelectionArea, SelectionItem} from './selection';
export {useShortcut, type ShortcutOptions} from './shortcuts';
export {system, type System} from './system';
export {useCloseRequest, useWindow, useWindowTitle, Window, WindowDragArea} from './window';
