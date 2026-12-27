import {
  useContext,
  useEffect,
  useEffectEvent,
  useMemo,
  useState,
  useSyncExternalStore,
} from 'react';
import {
  BackHandler,
  DeviceEventEmitter,
  RootTagContext,
  StyleSheet,
  TurboModuleRegistry,
  View,
} from 'react-native';
import ReactFabric from '#react-native/Libraries/Renderer/shims/ReactFabric';

const NativeWindow = TurboModuleRegistry.getEnforcing('Window');

// The tag of the main window's root view. React Native's all end in 1, and it has 11 for
// what shows errors.
const MAIN = 1;
let lastTag = 11;

// Those that are open, by the tags of their root views.
const windows = new Map();
// What components want of them has an id that's greater for newer ones.
let lastId = 0;

function track(tag, title, close) {
  const window = {
    tag,
    titles: new Map(),
    closeHandlers: new Map(),
    // When no component wants another.
    ownTitle: title,
    // What the native side was told.
    title,
    // It always does for those that only the app can close.
    asksBeforeClosing: tag !== MAIN,
    state: {isMaximized: false, isFullScreen: false},
    actions: {
      close,
      minimize: () => NativeWindow.minimize(tag),
      setMaximized: isMaximized => NativeWindow.setMaximized(tag, isMaximized),
      setFullScreen: isFullScreen => NativeWindow.setFullScreen(tag, isFullScreen),
    },
  };
  windows.set(tag, window);
  return window;
}

track(MAIN, null, () => BackHandler.exitApp()).state = NativeWindow.getState();

/**
 * Another window of the app, which is open for as long as this is mounted. What's in it can
 * use the same state and contexts as what's around this. The app ends with its main window,
 * even if others are open.
 *
 * The sizes are in logical pixels and without the title bar. They're only for when it opens.
 *
 * @param {object} props
 * @param {string | null} [props.title] The main window's first title if there's none.
 * @param {number} [props.width]
 * @param {number} [props.height]
 * @param {number} [props.minWidth] How small the user can make it.
 * @param {number} [props.minHeight]
 * @param {() => void} [props.onRequestClose] Called when the user closes it, which only
 *   happens once this isn't mounted any more.
 * @param {import('react').ReactNode} [props.children]
 * @returns {import('react').ReactNode}
 */
export function Window({
  title = null,
  width = 800,
  height = 600,
  minWidth = 0,
  minHeight = 0,
  onRequestClose,
  children,
}) {
  // Nothing until the window is there.
  const [opened, setOpened] = useState(null);
  const close = useEffectEvent(() => onRequestClose?.());
  useEffect(() => {
    lastTag += 10;
    const window = track(lastTag, title, () => close());
    const subscription = DeviceEventEmitter.addListener('windowOpened', tag => {
      if (tag === window.tag) {
        // The renderer takes its containers like this.
        setOpened({window, container: {containerTag: tag, publicInstance: null}});
      }
    });
    NativeWindow.open(window.tag, title, width, height, minWidth, minHeight);
    return () => {
      subscription.remove();
      windows.delete(window.tag);
      NativeWindow.close(window.tag);
    };
  }, []);
  useEffect(() => {
    if (opened) {
      opened.window.ownTitle = title;
      updateTitle(opened.window);
    }
  }, [opened, title]);
  if (!opened) {
    return null;
  }
  return ReactFabric.createPortal(
    <RootTagContext.Provider value={opened.window.tag}>
      {/* Touches in it aren't for what's around this, like in a `Modal`. */}
      <View
        pointerEvents="box-none"
        onStartShouldSetResponder={() => true}
        // Fingers can still scroll.
        onShouldBlockNativeResponder={() => false}
        style={styles.root}>
        {children}
      </View>
    </RootTagContext.Provider>,
    opened.container,
  );
}

const styles = StyleSheet.create({root: {flex: 1}});

/**
 * How the component's window is shown, which the user can change too, and functions that
 * change it.
 *
 * `close` doesn't ask first, unlike the window's close button. In a `Window`, it calls
 * `onRequestClose`.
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
  const window = useOwnWindow();
  const state = useSyncExternalStore(subscribe, () => window.state);
  return {...state, ...window.actions};
}

function useOwnWindow() {
  const tag = useContext(RootTagContext);
  // It's the same even if the window closes before the component is gone.
  return useMemo(() => windows.get(tag), [tag]);
}

function subscribe(onChange) {
  const subscription = DeviceEventEmitter.addListener('windowStateChanged', onChange);
  return () => subscription.remove();
}

/**
 * Gives the component's window a title. If it's null, the window has the one it opened with,
 * or the one of its `Window`.
 *
 * If several components do, the window has the title of the one that did last.
 *
 * @param {string | null} [title]
 */
export function useWindowTitle(title) {
  const window = useOwnWindow();
  useWish(window, window.titles, title, updateTitle);
}

/**
 * Calls a function when the user closes the component's window, instead of closing it or
 * calling the `onRequestClose` of its `Window`. If it's null, that's what happens. The
 * `close` of `useWindow` doesn't ask.
 *
 * If several components do, only the one that did last is asked.
 *
 * @param {(() => void) | null} [handler]
 */
export function useCloseRequest(handler) {
  const window = useOwnWindow();
  useWish(window, window.closeHandlers, handler, updateClosing);
}

function useWish(window, wishes, value, update) {
  const isActive = value != null;
  // Made while rendering, because effects run for children first, and a child is newer
  // than what it's in.
  const id = useMemo(() => (isActive ? ++lastId : null), [isActive]);
  useEffect(() => {
    if (id != null) {
      wishes.set(id, value);
      update(window);
    }
  }, [id, value]);
  // Not together with the above, so that nothing older shows in between.
  useEffect(() => {
    if (id != null) {
      return () => {
        wishes.delete(id);
        update(window);
      };
    }
  }, [id]);
}

function newest(wishes) {
  return wishes.get(Math.max(...wishes.keys())) ?? null;
}

function updateTitle(window) {
  const wanted = newest(window.titles) ?? window.ownTitle;
  if (wanted !== window.title) {
    window.title = wanted;
    NativeWindow.setTitle(window.tag, wanted);
  }
}

function updateClosing(window) {
  const wanted = window.tag !== MAIN || window.closeHandlers.size > 0;
  if (wanted !== window.asksBeforeClosing) {
    window.asksBeforeClosing = wanted;
    NativeWindow.askBeforeClosing(window.tag, wanted);
  }
}

// Added before any component's, which read the state.
DeviceEventEmitter.addListener('windowStateChanged', ({window: tag, ...state}) => {
  const window = windows.get(tag);
  if (window) {
    window.state = state;
  }
});

DeviceEventEmitter.addListener('windowCloseRequested', tag => {
  const window = windows.get(tag);
  if (!window) {
    return;
  }
  // The function may be gone since the window was told.
  const handler = newest(window.closeHandlers) ?? window.actions.close;
  try {
    handler();
  } finally {
    // Until then the app counts as stuck, and then the main window can close without it.
    NativeWindow.asked(tag);
  }
});
