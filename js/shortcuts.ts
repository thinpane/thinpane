import {useContext, useEffect, useEffectEvent, useMemo} from 'react';
import {RootTagContext, TurboModuleRegistry, type TurboModule} from 'react-native';
import RawEventEmitter from '#react-native/Libraries/Core/RawEventEmitter';

interface Spec extends TurboModule {
  /** The window is known by the tag of its root view. */
  add(window: number, id: number, keys: string, whileTyping: boolean, repeats: boolean): void;
  remove(window: number, id: number): void;
}

const Shortcuts = TurboModuleRegistry.getEnforcing<Spec>('ThinpaneShortcuts');

let lastId = 0;

export interface ShortcutOptions {
  /**
   * Whether it also gets keys that the `TextInput` with the focus would use, like the arrows,
   * Enter or letters. Those with Ctrl, Alt or Meta it always gets. False by default.
   */
  whileTyping?: boolean;
  /** Whether the function is called again and again while the keys are held. False by default. */
  repeats?: boolean;
}

/**
 * Calls a function when some keys are pressed in the component's window, whatever has the
 * focus there. If it's null, the keys do what they would without this.
 *
 * Keys are written like `Mod+Shift+K`, `Escape` or `?`. `Mod` is Command on macOS and
 * Ctrl elsewhere, and there are `Ctrl`, `Alt`, `Shift` and `Meta` too. Letters and
 * digits can have any of them. Other characters are written as they're typed, so
 * without `Shift`. The other keys have the names that events have for them, except
 * for `Space`.
 *
 * If several components want the same keys, the one that did last gets them.
 */
export function useShortcut(
  keys: string,
  handler?: (() => void) | null,
  {whileTyping = false, repeats = false}: ShortcutOptions = {},
) {
  const window = Number(useContext(RootTagContext));
  const isActive = handler != null;
  // Made while rendering, because effects run for children first, and a child is newer
  // than what it's in.
  const id = useMemo(() => (isActive ? ++lastId : null), [isActive, keys]);
  const onPress = useEffectEvent(() => handler?.());
  useEffect(() => {
    if (id == null) {
      return;
    }
    Shortcuts.add(window, id, keys, whileTyping, repeats);
    // Unlike with `DeviceEventEmitter`, React draws what a press changes before the next one.
    const subscription = RawEventEmitter.addListener('shortcutPressed', ({nativeEvent}) => {
      if (nativeEvent.id === id) {
        onPress();
      }
    });
    return () => {
      subscription.remove();
      Shortcuts.remove(window, id);
    };
  }, [window, id, keys, whileTyping, repeats]);
}
