// The windows that are open, which everything that's for one of them shares.

import {useContext, useMemo, useSyncExternalStore} from 'react';
import {
  BackHandler,
  DeviceEventEmitter,
  RootTagContext,
  TurboModuleRegistry,
  type ScaledSize,
  type TurboModule,
} from 'react-native';

// All but the last are about the window with this tag.
interface Spec extends TurboModule {
  open(
    tag: number,
    title: string | null,
    width: number,
    height: number,
    minWidth: number,
    minHeight: number,
    hasCustomTitleBar: boolean,
  ): void;
  close(tag: number): void;
  setTitle(tag: number, title: string | null): void;
  askBeforeClosing(tag: number, asks: boolean): void;
  asked(tag: number): void;
  minimize(tag: number): void;
  setMaximized(tag: number, isMaximized: boolean): void;
  setFullScreen(tag: number, isFullScreen: boolean): void;
  /** Says that the last press was on the window's title bar, and on nothing in it. */
  pressTitleBar(tag: number): void;
  /** The system's, where the mouse is. */
  showMenu(tag: number): void;
  /** The main window's. */
  getState(): WindowState;
}

export const NativeWindow = TurboModuleRegistry.getEnforcing<Spec>('ThinpaneWindow');

export interface WindowState {
  isMaximized: boolean;
  isFullScreen: boolean;
  /**
   * The space that the system's buttons take in a custom title bar, on macOS. It's 0 elsewhere,
   * and in full screen. `titleBarButtons` says which buttons the title bar needs itself.
   */
  titleBarInsets: {left: number; right: number};
}

export interface WindowActions {
  close: () => void;
  minimize: () => void;
  setMaximized: (isMaximized: boolean) => void;
  setFullScreen: (isFullScreen: boolean) => void;
}

/** What components want of a window, by ids that are greater for newer ones. */
export type Wishes<T> = Map<number, T>;

export interface OpenWindow {
  /** Of its root view. */
  tag: number;
  titles: Wishes<string>;
  closeHandlers: Wishes<() => void>;
  /** When no component wants another. */
  ownTitle: string | null;
  /** What the native side was told. */
  title: string | null;
  asksBeforeClosing: boolean;
  state: WindowState;
  /** None for the main window, as React Native knows that. */
  dimensions?: ScaledSize;
  actions: WindowActions;
}

// React Native's root views have tags that end in 1. The main window has the first, and what
// shows errors has 11.
export const MAIN = 1;
let lastTag = 11;

function makeWindow(tag: number, title: string | null, close: () => void): OpenWindow {
  return {
    tag,
    titles: new Map(),
    closeHandlers: new Map(),
    ownTitle: title,
    title,
    // It always does for those that only the app can close.
    asksBeforeClosing: tag !== MAIN,
    state: {
      isMaximized: false,
      isFullScreen: false,
      titleBarInsets: {left: 0, right: 0},
    },
    actions: {
      close,
      minimize: () => NativeWindow.minimize(tag),
      setMaximized: isMaximized => NativeWindow.setMaximized(tag, isMaximized),
      setFullScreen: isFullScreen => NativeWindow.setFullScreen(tag, isFullScreen),
    },
  };
}

const main = makeWindow(MAIN, null, () => BackHandler.exitApp());
main.state = NativeWindow.getState();

// By their tags.
const windows = new Map([[MAIN, main]]);
// The one that had the keyboard last, which may have closed.
let lastFocused = MAIN;

/** Adds one, with a tag of its own. */
export function addWindow(title: string | null, close: () => void) {
  lastTag += 10;
  const window = makeWindow(lastTag, title, close);
  windows.set(lastTag, window);
  return window;
}

export function removeWindow({tag}: OpenWindow) {
  windows.delete(tag);
  DeviceEventEmitter.emit('windowClosed', tag);
}

export function findWindow(tag: number) {
  return windows.get(tag);
}

/** The one that the user is using, or used last. */
export function windowInUse() {
  return windows.get(lastFocused) ?? main;
}

/** The one that the component is in. */
export function useOwnWindow() {
  const tag = useContext(RootTagContext);
  // It's the same even if the window closes before the component is gone. What shows errors
  // is in the main window.
  return useMemo(() => windows.get(Number(tag)) ?? main, [tag]);
}

/** Its size, which is none for the main window. */
export function useOwnDimensions() {
  const window = useOwnWindow();
  return useSyncExternalStore(onResize, () => window.dimensions);
}

/** Whether it's maximized or full screen. */
export function useOwnState() {
  const window = useOwnWindow();
  return useSyncExternalStore(onStateChange, () => window.state);
}

const onResize = (onChange: () => void) => listen('windowResized', onChange);
const onStateChange = (onChange: () => void) => listen('windowStateChanged', onChange);

export function listen(event: string, onChange: () => void) {
  const subscription = DeviceEventEmitter.addListener(event, onChange);
  return () => subscription.remove();
}

// Added before any component's, which read what these change.
DeviceEventEmitter.addListener('windowResized', (tag: number, dimensions: ScaledSize) => {
  const window = windows.get(tag);
  if (window) {
    window.dimensions = dimensions;
  }
});
DeviceEventEmitter.addListener(
  'windowStateChanged',
  ({window: tag, ...state}: WindowState & {window: number}) => {
    const window = windows.get(tag);
    if (window) {
      window.state = state;
    }
  },
);
DeviceEventEmitter.addListener('windowFocused', (tag: number) => {
  lastFocused = tag;
});
