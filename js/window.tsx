import {useEffect, useEffectEvent, useMemo, useState, type ReactNode} from 'react';
import {DeviceEventEmitter, StyleSheet, View, type ViewProps} from 'react-native';
import AppContainer from '#react-native/Libraries/ReactNative/AppContainer';
import ReactFabric, {
  type Container,
} from '#react-native/Libraries/Renderer/shims/ReactFabric';

import {
  addWindow,
  findWindow,
  MAIN,
  NativeWindow,
  removeWindow,
  useOwnState,
  useOwnWindow,
  type OpenWindow,
  type WindowActions,
  type WindowState,
  type Wishes,
} from './open-windows';
import AlertDialogs from './overrides/AlertDialog';
import {useTitleBarButtons, type TitleBarButtons} from './title-bar-buttons';

// Of what components want of a window.
let lastId = 0;

export interface WindowProps {
  /** The main window's first title if there's none. */
  title?: string | null;
  width?: number;
  height?: number;
  /** How small the user can make it. */
  minWidth?: number;
  minHeight?: number;
  /**
   * With `custom`, the system draws none, and a `WindowDragArea` can take its place. That can
   * look better than `system`, which is only small and plain where the system has none, like on
   * GNOME.
   */
  titleBar?: 'system' | 'custom';
  /** Called when the user closes it, which only happens once this isn't mounted any more. */
  onRequestClose?: () => void;
  children?: ReactNode;
}

/**
 * Another window of the app, which is open for as long as this is mounted. What's in it can
 * use the same state and contexts as what's around this. The app ends with its main window,
 * even if others are open.
 *
 * The sizes are in logical pixels and without the system's title bar. They and `titleBar` are
 * only for when it opens.
 */
export function Window({
  title = null,
  width = 800,
  height = 600,
  minWidth = 0,
  minHeight = 0,
  titleBar = 'system',
  onRequestClose,
  children,
}: WindowProps): ReactNode {
  // Nothing until the window is there.
  const [opened, setOpened] = useState<{window: OpenWindow; container: Container} | null>(null);
  const close = useEffectEvent(() => onRequestClose?.());
  useEffect(() => {
    const window = addWindow(title, () => close());
    const subscription = DeviceEventEmitter.addListener('windowOpened', (tag: number) => {
      if (tag === window.tag) {
        // The renderer takes its containers like this.
        setOpened({window, container: {containerTag: tag, publicInstance: null}});
      }
    });
    const isCustom = titleBar === 'custom';
    NativeWindow.open(window.tag, title, width, height, minWidth, minHeight, isCustom);
    return () => {
      subscription.remove();
      removeWindow(window);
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
    <View pointerEvents="box-none" {...responder} style={styles.root}>
      <AppContainer rootTag={opened.window.tag}>
        {children}
        <AlertDialogs />
      </AppContainer>
    </View>,
    opened.container,
  );
}

// Touches in it aren't for what's around this, like in a `Modal`.
const responder = {
  onStartShouldSetResponder: () => true,
  // Fingers can still scroll. React Native's types don't have this one.
  onShouldBlockNativeResponder: () => false,
};

const styles = StyleSheet.create({root: {flex: 1}});

/**
 * A view that moves its window when it's dragged with the mouse, like a title bar. A double
 * click maximizes the window or gives it its usual size again, and a right click opens the
 * system's menu for it, on Wayland and Windows.
 *
 * What reacts to presses in it still does, and doesn't move the window.
 */
export function WindowDragArea(props: ViewProps): ReactNode {
  const {tag} = useOwnWindow();
  return (
    <View
      {...props}
      onStartShouldSetResponder={() => true}
      onResponderGrant={event => {
        NativeWindow.pressTitleBar(tag);
        props.onResponderGrant?.(event);
      }}
      onPointerDown={event => {
        if (event.nativeEvent.button === 2) {
          NativeWindow.showMenu(tag);
        }
        props.onPointerDown?.(event);
      }}
    />
  );
}

/**
 * How the component's window is shown, which the user can change too, and functions that
 * change it.
 *
 * `close` doesn't ask first, unlike the window's close button. In a `Window`, it calls
 * `onRequestClose`.
 */
export function useWindow(): WindowState & TitleBarButtons & WindowActions {
  return {
    ...useOwnState(),
    titleBarButtons: useTitleBarButtons(),
    ...useOwnWindow().actions,
  };
}

/**
 * Gives the component's window a title. If it's null, the window has the one it opened with,
 * or the one of its `Window`.
 *
 * If several components do, the window has the title of the one that did last.
 */
export function useWindowTitle(title?: string | null) {
  const window = useOwnWindow();
  useWish(window, window.titles, title, updateTitle);
}

/**
 * Calls a function when the user closes the component's window, instead of closing it or
 * calling the `onRequestClose` of its `Window`. If it's null, that's what happens. The
 * `close` of `useWindow` doesn't ask.
 *
 * If several components do, only the one that did last is asked.
 */
export function useCloseRequest(handler?: (() => void) | null) {
  const window = useOwnWindow();
  useWish(window, window.closeHandlers, handler, updateClosing);
}

function useWish<T>(
  window: OpenWindow,
  wishes: Wishes<T>,
  value: T | null | undefined,
  update: (window: OpenWindow) => void,
) {
  const isActive = value != null;
  // Made while rendering, because effects run for children first, and a child is newer
  // than what it's in.
  const id = useMemo(() => (isActive ? ++lastId : null), [isActive]);
  useEffect(() => {
    if (id != null && value != null) {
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

function newest<T>(wishes: Wishes<T>) {
  return wishes.get(Math.max(...wishes.keys())) ?? null;
}

function updateTitle(window: OpenWindow) {
  const wanted = newest(window.titles) ?? window.ownTitle;
  if (wanted !== window.title) {
    window.title = wanted;
    NativeWindow.setTitle(window.tag, wanted);
  }
}

function updateClosing(window: OpenWindow) {
  const wanted = window.tag !== MAIN || window.closeHandlers.size > 0;
  if (wanted !== window.asksBeforeClosing) {
    window.asksBeforeClosing = wanted;
    NativeWindow.askBeforeClosing(window.tag, wanted);
  }
}

DeviceEventEmitter.addListener('windowCloseRequested', (tag: number) => {
  const window = findWindow(tag);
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
