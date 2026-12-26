import {useEffect, useRef, useSyncExternalStore} from 'react';
import {
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  TurboModuleRegistry,
  useColorScheme,
  View,
} from 'react-native';

import {closeAlert, currentAlert, subscribe} from './Alert';
import {ACCENT, FilledButton} from './Button';

/** Shows the alerts, one at a time. */
export default function AlertDialogs() {
  const alert = useSyncExternalStore(subscribe, currentAlert);
  return alert && <AlertDialog key={alert.id} alert={alert} />;
}

function AlertDialog({alert}) {
  const {title, message, type, defaultValue = '', keyboardType, options} = alert;
  const systemScheme = useColorScheme();
  const {userInterfaceStyle} = options;
  const isDark =
    (userInterfaceStyle === 'light' || userInterfaceStyle === 'dark'
      ? userInterfaceStyle
      : systemScheme) === 'dark';
  const colors = isDark ? dark : light;

  const words = systemWords();
  // Not in the state, because Enter can come before that's rendered.
  const typed = useRef({text: defaultValue, password: ''});
  const passwordField = useRef(null);
  const hasLogin = type === 'login-password';
  const hasField = hasLogin || type === 'plain-text' || type === 'secure-text';

  const buttons = arrange(alert.buttons);
  const cancel = buttons.find(button => button.style === 'cancel');
  const main = mainButton(alert.buttons);
  const press = button =>
    closeAlert(alert, () => {
      if (hasField) {
        const {text, password} = typed.current;
        button.onPress?.(hasLogin ? {login: text, password} : text);
      } else {
        button.onPress?.();
      }
    });
  const dismiss = () => {
    if (options.cancelable) {
      closeAlert(alert, options.onDismiss);
    }
  };
  const requestClose = () => {
    if (cancel) {
      press(cancel);
    } else if (options.cancelable || buttons.length > 1) {
      dismiss();
    } else {
      press(buttons[0]);
    }
  };
  const submit = () => main && press(main);

  const field = {
    placeholderTextColor: colors.placeholder,
    style: [styles.field, {color: colors.text, backgroundColor: colors.field}],
  };
  return (
    <Modal transparent animationType="fade" onRequestClose={requestClose}>
      <Pressable focusable={false} accessible={false} onPress={dismiss} style={styles.backdrop}>
        <View
          role="alertdialog"
          aria-label={title || message}
          onStartShouldSetResponder={() => true}
          style={[styles.dialog, {backgroundColor: colors.dialog}]}>
          {!!title && <Text style={[styles.title, {color: colors.text}]}>{title}</Text>}
          {!!message && (
            <ScrollView style={styles.message}>
              <Text style={[styles.messageText, {color: colors.text}]}>{message}</Text>
            </ScrollView>
          )}
          {hasField && (
            <TextInput
              {...field}
              autoFocus
              aria-label={hasLogin ? words.login : title || message}
              placeholder={hasLogin ? words.login : undefined}
              keyboardType={keyboardType}
              secureTextEntry={type === 'secure-text'}
              defaultValue={defaultValue}
              onChangeText={text => (typed.current.text = text)}
              onSubmitEditing={() => (hasLogin ? passwordField.current.focus() : submit())}
              submitBehavior="submit"
            />
          )}
          {hasLogin && (
            <TextInput
              {...field}
              ref={passwordField}
              aria-label={words.password}
              placeholder={words.password}
              secureTextEntry
              onChangeText={password => (typed.current.password = password)}
              onSubmitEditing={submit}
              submitBehavior="submit"
            />
          )}
          <View style={buttons.length > 2 ? styles.column : styles.row}>
            {buttons.map((button, index) => (
              <AlertButton
                key={index}
                button={button}
                isMain={button === main}
                hasFocus={!hasField && button === (main ?? cancel ?? buttons[0])}
                isInRow={buttons.length <= 2}
                colors={colors}
                onPress={() => press(button)}
              />
            ))}
          </View>
        </View>
      </Pressable>
    </Modal>
  );
}

function AlertButton({button, isMain, hasFocus, isInRow, colors, onPress}) {
  const words = systemWords();
  const ref = useRef(null);
  // For Enter.
  useEffect(() => {
    if (hasFocus) {
      ref.current.focus();
    }
  }, [hasFocus]);
  const isDestructive = button.style === 'destructive';
  return (
    <FilledButton
      ref={ref}
      title={button.text || (button.style === 'cancel' ? words.cancel : words.ok)}
      color={isMain ? (isDestructive ? DESTRUCTIVE : ACCENT) : colors.button}
      textColor={isMain ? '#ffffff' : isDestructive ? colors.destructive : colors.text}
      shade={colors.shade}
      onPress={onPress}
      style={isInRow && styles.buttonInRow}
    />
  );
}

/** What isn't up to the app, in the user's language. */
const systemWords = () => TurboModuleRegistry.getEnforcing('SystemWords').getConstants();

/** Where iOS has them: to cancel is on the left of two, and at the bottom of more. */
function arrange(buttons) {
  const isCancel = button => button.style === 'cancel';
  const cancel = buttons.filter(isCancel);
  const others = buttons.filter(button => !isCancel(button));
  return buttons.length > 2 ? [...others, ...cancel] : [...cancel, ...others];
}

/** What Enter does. Nothing is destroyed with it, unless the app wants that. */
function mainButton(buttons) {
  const last = buttons.findLast(button => button.style !== 'cancel') ?? buttons[0];
  return (
    buttons.find(button => button.isPreferred) ??
    (last.style === 'destructive' ? undefined : last)
  );
}

const DESTRUCTIVE = '#c01c28';

const light = {
  dialog: '#ffffff',
  text: '#202020',
  placeholder: '#6a6a6a',
  field: '#ececec',
  button: '#ececec',
  destructive: '#b01822',
  shade: '#000000',
};

const dark = {
  dialog: '#303030',
  text: '#ffffff',
  placeholder: '#a8a8a8',
  field: '#444444',
  button: '#444444',
  destructive: '#ffa09a',
  shade: '#ffffff',
};

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    padding: 20,
    backgroundColor: '#00000066',
  },
  dialog: {
    width: '100%',
    maxWidth: 340,
    maxHeight: '100%',
    padding: 20,
    gap: 12,
    borderRadius: 14,
    cursor: 'auto',
    boxShadow: '0 4px 20px #00000040',
  },
  title: {fontSize: 17, fontWeight: 'bold', textAlign: 'center'},
  message: {flexGrow: 0, flexShrink: 1},
  messageText: {fontSize: 14, lineHeight: 20, textAlign: 'center'},
  field: {paddingHorizontal: 10, paddingVertical: 8, borderRadius: 8, fontSize: 14},
  row: {flexDirection: 'row', gap: 10, marginTop: 6},
  column: {gap: 8, marginTop: 6},
  buttonInRow: {flex: 1},
});
