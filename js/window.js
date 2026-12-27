import {useEffect, useMemo, useSyncExternalStore} from 'react';
import {BackHandler, DeviceEventEmitter, TurboModuleRegistry} from 'react-native';

const Window = TurboModuleRegistry.getEnforcing('Window');

// What components want, by an id that's greater for newer ones.
const titles = new Map();
const closeHandlers = new Map();
let lastId = 0;
// What the window was told.
let title = null;
let asksBeforeClosing = false;
// Whether it's maximized or full screen.
let state = Window.getState();

/**
 * How the window is shown, which the user can change too, and functions that change it.
 *
 * `close` doesn't ask first, unlike the window's close button.
 *
 * @returns {{
 *   isMaximized: boolean,
 *   isFullScreen: boolean,
 *   close: () => void,
 *   minimize: () => void,
 *   setMaximized: (isMaximized: boolean) => void,
 *   setFullScreen: (isFullScreen: boolean) => void,
 * }}
 */
export function useWindow() {
  const {isMaximized, isFullScreen} = useSyncExternalStore(subscribe, getState);
  return {isMaximized, isFullScreen, close, minimize, setMaximized, setFullScreen};
}

function subscribe(onChange) {
  const subscription = DeviceEventEmitter.addListener('windowStateChanged', onChange);
  return () => subscription.remove();
}

function getState() {
  return state;
}

function close() {
  BackHandler.exitApp();
}

function minimize() {
  Window.minimize();
}

function setMaximized(isMaximized) {
  Window.setMaximized(isMaximized);
}

function setFullScreen(isFullScreen) {
  Window.setFullScreen(isFullScreen);
}

/**
 * Gives the window a title. If it's null, the window has the one it opened with.
 *
 * If several components do, the window has the title of the one that did last.
 *
 * @param {string | null} [title]
 */
export function useWindowTitle(title) {
  useWish(titles, title, updateTitle);
}

/**
 * Calls a function when the user closes the window, instead of closing it. If it's null,
 * the window closes. `BackHandler.exitApp()` closes it without asking.
 *
 * If several components do, only the one that did last is asked.
 *
 * @param {(() => void) | null} [handler]
 */
export function useCloseRequest(handler) {
  useWish(closeHandlers, handler, updateClosing);
}

function useWish(wishes, value, update) {
  const isActive = value != null;
  // Made while rendering, because effects run for children first, and a child is newer
  // than what it's in.
  const id = useMemo(() => (isActive ? ++lastId : null), [isActive]);
  useEffect(() => {
    if (id != null) {
      wishes.set(id, value);
      update();
    }
  }, [id, value]);
  // Not together with the above, so that nothing older shows in between.
  useEffect(() => {
    if (id != null) {
      return () => {
        wishes.delete(id);
        update();
      };
    }
  }, [id]);
}

function newest(wishes) {
  return wishes.get(Math.max(...wishes.keys())) ?? null;
}

function updateTitle() {
  const wanted = newest(titles);
  if (wanted !== title) {
    title = wanted;
    Window.setTitle(title);
  }
}

function updateClosing() {
  const wanted = closeHandlers.size > 0;
  if (wanted !== asksBeforeClosing) {
    asksBeforeClosing = wanted;
    Window.askBeforeClosing(wanted);
  }
}

// Added before any component's, which read the state.
DeviceEventEmitter.addListener('windowStateChanged', newState => {
  state = newState;
});

DeviceEventEmitter.addListener('windowCloseRequested', () => {
  // The function may be gone since the window was told.
  const handler = newest(closeHandlers) ?? BackHandler.exitApp;
  try {
    handler();
  } finally {
    // Until then the app counts as stuck, and then the window can close without it.
    Window.asked();
  }
});
