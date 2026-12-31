// The buttons that the desktop has in title bars, which are the same for all windows.

import {useSyncExternalStore} from 'react';
import {
  DeviceEventEmitter,
  TurboModuleRegistry,
  type EventSubscription,
  type TurboModule,
} from 'react-native';

import {listen} from './open-windows';

/** From left to right. */
type Side = readonly ('minimize' | 'maximize' | 'close')[];

interface Buttons {
  left: Side;
  right: Side;
}

export interface TitleBarButtons {
  /**
   * The buttons that a custom title bar should have on each side, from left to right. On GNOME
   * the user chooses them. Windows and desktops that don't say have all three on the right.
   *
   * On macOS there are none, because the system's own buttons are on top of the title bar.
   * `titleBarInsets` is the space to leave for them. A title bar that uses both is right
   * everywhere.
   */
  titleBarButtons: Buttons;
}

interface Spec extends TurboModule {
  get(): Buttons;
  onChange(listener: (buttons: Buttons) => void): EventSubscription;
}

const NativeButtons = TurboModuleRegistry.getEnforcing<Spec>('ThinpaneTitleBarButtons');

const EVENT = 'titleBarButtonsChanged';

// Before asking for the first ones, so that no change is missed.
NativeButtons.onChange(changed => {
  buttons = changed;
  DeviceEventEmitter.emit(EVENT);
});
let buttons = NativeButtons.get();

const onButtonsChange = (onChange: () => void) => listen(EVENT, onChange);

export function useTitleBarButtons() {
  return useSyncExternalStore(onButtonsChange, () => buttons);
}
