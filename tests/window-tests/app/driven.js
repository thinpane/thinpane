// What scripts of `thinpane drive` use.

import {useRef, useState} from 'react';
import {
  AppRegistry,
  BackHandler,
  Button,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import {Window} from 'thinpane';

import {styles} from './styles';

function Broken() {
  return missing;
}

const complain = () => console.error('Not so bad');

const fail = () => {
  throw new Error('Something is wrong');
};

// Three ways to fail, of which the app only survives the first two.
function Failing() {
  const [isBroken, setIsBroken] = useState(false);
  return (
    <View style={styles.window}>
      <Button title="Complain" onPress={complain} />
      <Button title="Throw" onPress={fail} />
      <Button title="Break" onPress={() => setIsBroken(true)} />
      {isBroken && <Broken />}
    </View>
  );
}

function FailingLater() {
  return (
    <View style={styles.window}>
      <Button title="Complain" onPress={complain} />
      <Button title="Throw later" onPress={() => setTimeout(fail, 500)} />
      <Button title="Reject" onPress={async () => fail()} />
    </View>
  );
}

// What elements can be told apart by.
function Described() {
  const [pressed, setPressed] = useState('nothing');
  const button = hint => (
    <Pressable role="button" accessibilityHint={hint} onPress={() => setPressed(hint)}>
      <Text>Save</Text>
    </Pressable>
  );
  return (
    <View style={styles.window}>
      <Text>Pressed {pressed}</Text>
      {button('One "file"')}
      {button('All (even (hidden)) files')}
      <View role="slider" aria-label="Volume" aria-valuemin={-9} aria-valuenow={-5} />
      <View role="slider" aria-label="Volume" aria-valuemax={100} aria-valuenow={40} />
      {roles.map(role => (
        <View key={role} role={role} aria-label={`A ${role}`} style={{height: 5}} />
      ))}
    </View>
  );
}

const roles = [
  ...['alert', 'alertdialog', 'application', 'article', 'banner', 'button', 'cell', 'checkbox'],
  ...['columnheader', 'combobox', 'complementary', 'contentinfo', 'definition', 'dialog'],
  ...['directory', 'document', 'feed', 'figure', 'form', 'grid', 'group', 'heading', 'img', 'link'],
  ...['list', 'listitem', 'log', 'main', 'marquee', 'math', 'menu', 'menubar', 'menuitem', 'meter'],
  ...['navigation', 'note', 'option', 'progressbar', 'radio', 'radiogroup', 'region', 'row'],
  ...['rowgroup', 'rowheader', 'scrollbar', 'search', 'searchbox', 'separator', 'slider'],
  ...['spinbutton', 'status', 'switch', 'tab', 'table', 'tablist', 'tabpanel', 'term', 'timer'],
  ...['toolbar', 'tooltip', 'tree', 'treegrid', 'treeitem'],
];

// Both windows have a field, and the other one is larger.
function TwoWindows() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <View style={styles.window}>
      <Button title="Open" onPress={() => setIsOpen(true)} />
      <TextInput aria-label="First" />
      {isOpen && (
        <Window title="Other" width={300} height={250} onRequestClose={() => setIsOpen(false)}>
          <Button title="Close" onPress={() => setIsOpen(false)} />
          <TextInput aria-label="Second" />
        </Window>
      )}
    </View>
  );
}

// The button is behind what closes the menu, and a text that lets the mouse through is in
// front of the field.
function Covered() {
  const [isOpen, setIsOpen] = useState(true);
  const [isSent, setIsSent] = useState(false);
  return (
    <View style={styles.window}>
      <View>
        <TextInput aria-label="Message" />
        <Text pointerEvents="none" style={StyleSheet.absoluteFill}>
          Write something
        </Text>
      </View>
      <Button title={isSent ? 'Sent' : 'Send'} onPress={() => setIsSent(true)} />
      {isOpen && (
        <Pressable
          aria-label="Close the menu"
          onPress={() => setIsOpen(false)}
          style={[StyleSheet.absoluteFill, {top: 30}]}
        />
      )}
    </View>
  );
}

// Says what the mouse does.
function Mouse() {
  const [last, setLast] = useState('Nothing');
  const [width, setWidth] = useState(50);
  const [tip, setTip] = useState(null);
  const start = useRef(null);
  const press = event => setLast(`Button ${event.nativeEvent.button}`);
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <Text>{last}</Text>
      <View
        role="button"
        aria-disabled
        aria-label="Save"
        onPointerEnter={() => setTip('Nothing to save')}
        onPointerLeave={() => setTip(null)}
        style={{height: 20}}
      />
      {tip && <Text>{tip}</Text>}
      <View role="button" aria-label="More" onPointerDown={press} style={{height: 20}} />
      <View
        role="separator"
        aria-label={`Edge at ${width}`}
        onStartShouldSetResponder={() => true}
        onResponderGrant={event => (start.current = event.nativeEvent.pageX)}
        onResponderMove={event => setWidth(50 + event.nativeEvent.pageX - start.current)}
        style={{marginLeft: width, width: 10, height: 20}}
      />
      <View
        role="listitem"
        aria-label="a.txt"
        onPointerDown={() => setLast('Lifted')}
        style={{height: 20}}
      />
      <View
        role="list"
        aria-label="Files"
        onPointerUp={() => setLast(before => `${before} and dropped`)}
        style={{height: 40}}
      />
      <ScrollView role="list" accessibilityLabel="Rows" style={{height: 40, flexGrow: 0}}>
        {['One', 'Two', 'Three', 'Four'].map(name => (
          <Text key={name} style={{height: 20}}>
            {name}
          </Text>
        ))}
      </ScrollView>
      <TextInput aria-label="Message" />
    </View>
  );
}

// Ends a moment after it's pressed.
function Ending() {
  const end = () => {
    console.log('The end');
    BackHandler.exitApp();
  };
  return (
    <View style={styles.window}>
      <Button title="End" onPress={() => setTimeout(end, 500)} />
    </View>
  );
}

AppRegistry.registerComponent('Failing', () => Failing);
AppRegistry.registerComponent('FailingLater', () => FailingLater);
AppRegistry.registerComponent('Described', () => Described);
AppRegistry.registerComponent('TwoWindows', () => TwoWindows);
AppRegistry.registerComponent('Covered', () => Covered);
AppRegistry.registerComponent('Mouse', () => Mouse);
AppRegistry.registerComponent('Ending', () => Ending);
