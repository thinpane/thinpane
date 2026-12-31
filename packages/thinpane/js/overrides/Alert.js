// Queues dialogs, which `AlertDialog` shows in the window that's in use. They take what
// React Native has for iOS, and `cancelable` and `onDismiss` from Android.

import {DeviceEventEmitter} from 'react-native';

import {findWindow, MAIN, windowInUse} from '../open-windows';

let alerts = [];
let lastId = 0;
const listeners = new Set();

function setAlerts(next) {
  alerts = next;
  listeners.forEach(listener => listener());
}

/** The one that a window shows, if any. Its others wait for it. */
export function currentAlert(tag) {
  // The main window has those of windows that closed.
  return alerts.find(alert => (findWindow(alert.window) ? alert.window : MAIN) === tag);
}

export function subscribe(listener) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

DeviceEventEmitter.addListener('windowClosed', () => setAlerts(alerts));

/** Closes an alert, and then calls a function if it was still open. */
export function closeAlert(alert, callback) {
  if (alerts.includes(alert)) {
    setAlerts(alerts.filter(other => other !== alert));
    callback?.();
  }
}

export default class Alert {
  static alert(title, message, buttons, options) {
    Alert.prompt(title, message, buttons, 'default', undefined, undefined, options);
  }

  static prompt(
    title,
    message,
    callbackOrButtons,
    type = 'plain-text',
    defaultValue,
    keyboardType,
    options,
  ) {
    let buttons = callbackOrButtons;
    if (typeof callbackOrButtons === 'function' || !callbackOrButtons?.length) {
      const onPress = typeof callbackOrButtons === 'function' ? callbackOrButtons : undefined;
      buttons = [{onPress}];
      if (type !== 'default') {
        buttons.unshift({style: 'cancel'});
      }
    }
    const alert = {
      id: ++lastId,
      window: windowInUse().tag,
      title,
      message,
      buttons,
      type,
      // What's in its fields, which the dialog keeps up to date.
      typed: {text: defaultValue ?? '', password: ''},
      keyboardType,
      options: options ?? {},
    };
    setAlerts([...alerts, alert]);
  }
}
