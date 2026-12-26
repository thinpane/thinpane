// Queues dialogs, which `AlertDialog` shows next to the app. They take what React Native
// has for iOS, and `cancelable` and `onDismiss` from Android.

let alerts = [];
let lastId = 0;
const listeners = new Set();

function setAlerts(next) {
  alerts = next;
  listeners.forEach(listener => listener());
}

/** The one that's shown, if any. The others wait for it. */
export function currentAlert() {
  return alerts[0];
}

export function subscribe(listener) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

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
