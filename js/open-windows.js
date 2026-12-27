// The windows that are open, which everything that's for one of them shares.

import {useContext, useMemo, useSyncExternalStore} from 'react';
import {DeviceEventEmitter, RootTagContext} from 'react-native';

// The tag of the main window's root view. React Native's all end in 1, and it has 11 for
// what shows errors.
export const MAIN = 1;
let lastTag = 11;

// By the tags of their root views.
const windows = new Map([[MAIN, {tag: MAIN}]]);
// The one that had the keyboard last, which may have closed.
let lastFocused = MAIN;

/** Adds one, with a tag of its own. */
export function addWindow() {
  lastTag += 10;
  const window = {tag: lastTag};
  windows.set(lastTag, window);
  return window;
}

export function removeWindow({tag}) {
  windows.delete(tag);
  DeviceEventEmitter.emit('windowClosed', tag);
}

export function findWindow(tag) {
  return windows.get(tag);
}

/** The one that the user is using, or used last. */
export function windowInUse() {
  return windows.get(lastFocused) ?? windows.get(MAIN);
}

/** The one that the component is in. */
export function useOwnWindow() {
  const tag = useContext(RootTagContext);
  // It's the same even if the window closes before the component is gone.
  return useMemo(() => windows.get(tag), [tag]);
}

/** Its size, which is none for the main window, as React Native knows that. */
export function useOwnDimensions() {
  const window = useOwnWindow();
  return useSyncExternalStore(subscribe, () => window?.dimensions);
}

function subscribe(onChange) {
  const subscription = DeviceEventEmitter.addListener('windowResized', onChange);
  return () => subscription.remove();
}

// Added before any component's, which read what these change.
DeviceEventEmitter.addListener('windowResized', (tag, dimensions) => {
  const window = windows.get(tag);
  if (window) {
    window.dimensions = dimensions;
  }
});
DeviceEventEmitter.addListener('windowFocused', tag => {
  lastFocused = tag;
});
