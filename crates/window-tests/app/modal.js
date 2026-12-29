import {useRef, useState} from 'react';
import {
  ActivityIndicator,
  Alert,
  AppRegistry,
  Modal,
  Pressable,
  ScrollView,
  Text,
  TextInput,
  View,
} from 'react-native';
import {useShortcut} from 'thinpane';

import {FocusedButton} from './input';
import {styles} from './styles';

// The button opens a modal from inside a small view that cuts off what's in it. The first
// button in there opens another in the same way, and the second closes everything, which
// makes the window blue. Escape does that too, but only without modals.
function Modals() {
  const [open, setOpen] = useState(0);
  const [isBlue, setIsBlue] = useState(false);
  const closeAll = () => {
    setOpen(0);
    setIsBlue(true);
  };
  useShortcut('Escape', closeAll);
  const cut = {position: 'absolute', left: 150, top: 150, width: 10, height: 10, overflow: 'hidden'};
  return (
    <ScrollView style={{backgroundColor: isBlue ? '#0000ff' : '#ffffff'}}>
      <FocusedButton onPress={() => setOpen(1)} />
      <View style={cut}>
        <Modal transparent visible={open > 0} onRequestClose={() => setOpen(0)}>
          <View style={styles.backdrop}>
            <View style={{width: 150, height: 100, backgroundColor: '#ffff00'}}>
              <FocusedButton onPress={() => setOpen(2)} />
              <FocusedButton onPress={closeAll} />
              <Modal visible={open > 1} backdropColor="#00ffff" onRequestClose={() => setOpen(1)}>
                <FocusedButton onPress={closeAll} />
              </Modal>
            </View>
          </View>
        </Modal>
      </View>
      <View style={{height: 600}} />
    </ScrollView>
  );
}

// A press opens a blue modal, and another closes it again.
function MovingModal({animationType}) {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <Pressable onPress={() => setIsOpen(true)} style={{flex: 1, backgroundColor: '#ff0000'}}>
      <Modal visible={isOpen} animationType={animationType} backdropColor="#0000ff">
        <Pressable onPress={() => setIsOpen(false)} style={{flex: 1}} />
      </Modal>
    </Pressable>
  );
}

// A press opens a modal that blurs what's behind it, which is red on the left and blue on the
// right. Another closes it again.
function BlurringModal() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <Pressable onPress={() => setIsOpen(true)} style={{flex: 1, flexDirection: 'row'}}>
      <View style={{flex: 1, backgroundColor: '#ff0000'}} />
      <View style={{flex: 1, backgroundColor: '#0000ff'}} />
      <Modal transparent visible={isOpen} animationType="fade">
        <Pressable
          onPress={() => setIsOpen(false)}
          style={{flex: 1, backdropFilter: 'blur(16px)'}}
        />
      </Modal>
    </Pressable>
  );
}

// The modal closes 100 ms after it opens.
function FlashingModal() {
  const [isOpen, setIsOpen] = useState(false);
  const flash = () => {
    setIsOpen(true);
    setTimeout(() => setIsOpen(false), 100);
  };
  return (
    <ScrollView>
      <Pressable onPress={flash} style={{height: 200, backgroundColor: '#ff0000'}}>
        <Modal visible={isOpen} animationType="fade" backdropColor="#0000ff" />
      </Pressable>
      <ActivityIndicator />
    </ScrollView>
  );
}

// Has a button for each alert, 20 high, and below what was done with the last one.
function Alerts() {
  const [last, setLast] = useState('Nothing');
  const button = (text, more) => ({text, onPress: value => setLast(value ?? text), ...more});
  const alerts = [
    () => Alert.alert('Saved'),
    () =>
      Alert.alert('Delete this chat?', 'Its 24 messages can\'t be brought back.', [
        button('Cancel', {style: 'cancel'}),
        button('Delete', {style: 'destructive'}),
      ]),
    () =>
      Alert.alert(
        'Save the changes?',
        null,
        [button('Save'), button('Keep both'), button('Discard', {style: 'destructive'})],
        {cancelable: true, onDismiss: () => setLast('Dismissed'), userInterfaceStyle: 'dark'},
      ),
    () => Alert.prompt('New folder', 'What should it be called?', setLast, 'plain-text', 'Work'),
    () => Alert.prompt('Sign in', null, value => setLast(`${value.login}, ${value.password}`), 'login-password'),
    () => {
      Alert.alert('First', null, [button('One')]);
      Alert.alert('Second', null, [button('Two')]);
    },
    () => Alert.alert('Terms', 'All of this is important. '.repeat(60), [button('Agree')]),
  ];
  return (
    <View>
      {alerts.map((open, index) => (
        <Pressable
          key={index}
          role="button"
          aria-label={`Alert ${index}`}
          onPress={open}
          style={{height: 20, backgroundColor: index % 2 ? '#dddddd' : '#ffffff'}}
        />
      ))}
      <Text>{last}</Text>
    </View>
  );
}

// The first button opens an alert and focuses the input behind it, which makes the window
// green. The second takes the focus from the input, and the third focuses it again.
function FocusBehindAlert() {
  const input = useRef(null);
  const [isFocused, setIsFocused] = useState(false);
  const open = () => {
    Alert.alert('Saved');
    input.current.focus();
  };
  const buttons = [open, () => input.current.blur(), () => input.current.focus()];
  return (
    <View style={{flex: 1, backgroundColor: isFocused ? '#00ff00' : '#ff0000'}}>
      {buttons.map((onPress, index) => (
        <Pressable key={index} focusable={false} onPress={onPress} style={{height: 20}} />
      ))}
      <TextInput
        ref={input}
        onFocus={() => setIsFocused(true)}
        onBlur={() => setIsFocused(false)}
      />
    </View>
  );
}

AppRegistry.registerComponent('FocusBehindAlert', () => FocusBehindAlert);
AppRegistry.registerComponent('Alerts', () => Alerts);
AppRegistry.registerComponent('Modals', () => Modals);
AppRegistry.registerComponent('FadingModal', () => () => <MovingModal animationType="fade" />);
AppRegistry.registerComponent('SlidingModal', () => () => <MovingModal animationType="slide" />);
AppRegistry.registerComponent('BlurringModal', () => BlurringModal);
AppRegistry.registerComponent('FlashingModal', () => FlashingModal);
