import {LegendList} from '@legendapp/list/react-native';
import {useEffect, useRef, useState} from 'react';
import {
  AccessibilityInfo,
  AppRegistry,
  findNodeHandle,
  Image,
  Modal,
  Pressable,
  ScrollView,
  Text,
  TextInput,
  View,
} from 'react-native';
import {Window} from 'thinpane';

import {styles} from './styles';
import {Field} from './text_input';

// What a screen reader is told about the usual parts of an app. Pressing the first button
// changes some of it.
function Accessible() {
  const [isSent, setIsSent] = useState(false);
  return (
    <View style={styles.window}>
      <Text role="heading">Chats</Text>
      <Text>
        Two <Text style={{fontWeight: 'bold'}}>new</Text> messages
      </Text>
      <Pressable role="button" accessibilityHint="To everyone" onPress={() => setIsSent(true)}>
        <Text>Send</Text>
        <View>
          <Image alt="Paper plane" source={require('./images/small.png')} />
          <Image source={require('./images/small.png')} />
        </View>
      </Pressable>
      <Pressable role="button" aria-label="Close" disabled>
        <Text>x</Text>
      </Pressable>
      <View aria-live="polite">
        <Text>{isSent ? 'Sent' : 'Not sent'}</Text>
      </View>
      {!isSent && <Text>Draft</Text>}
      <Pressable aria-selected={isSent}>
        <Text>Alice</Text>
        <Text>Hello</Text>
        <Pressable role="button">
          <Text>Call</Text>
        </Pressable>
      </Pressable>
      <View role="list">
        <View role="listitem">
          <Text>One</Text>
        </View>
      </View>
      <View role="checkbox" aria-checked={isSent ? 'mixed' : true} aria-label="Sound" />
      <View role="switch" aria-checked aria-label="Dark" />
      <View role="progressbar" aria-label="Upload" aria-valuemax={10} aria-valuenow={4} aria-busy />
      <Text nativeID="name">Name</Text>
      <TextInput aria-labelledby="name" defaultValue="Bob" />
      <TextInput multiline placeholder="Message" readOnly />
      <TextInput secureTextEntry aria-label="Password" defaultValue="secret" />
      <Image source={require('./images/small.png')} />
      <Text aria-hidden>Hidden</Text>
      <View style={{display: 'none'}}>
        <Text>Not shown</Text>
      </View>
      <View importantForAccessibility="no" aria-label="Ignored">
        <Text>Shown</Text>
      </View>
      <View accessibilityElementsHidden>
        <Text>Hidden too</Text>
      </View>
    </View>
  );
}

// Only the box in front can be used, and only some of the list is in view.
function AccessibleDialog() {
  return (
    <View>
      <Text>Behind</Text>
      <View role="dialog" aria-label="Pick one" aria-modal style={{position: 'absolute', top: 20, left: 10}}>
        <ScrollView contentOffset={{y: 50}} style={{width: 80, height: 40, flexGrow: 0}}>
          {[1, 2, 3, 4, 5, 6].map(number => (
            <Text key={number} style={{height: 20}}>
              {number}
            </Text>
          ))}
        </ScrollView>
      </View>
    </View>
  );
}

// The header is in front of the rest, for its menu, which covers the first field once it opens.
// So are the headers that stick in the list.
function Raised() {
  const [isOpen, setIsOpen] = useState(false);
  const [picked, setPicked] = useState('Nothing');
  const button = (name, onPress) => (
    <Pressable role="button" onPress={onPress} style={{height: 30}}>
      <Text>{name}</Text>
    </Pressable>
  );
  return (
    <View style={{flex: 1}}>
      <View style={{zIndex: 1, height: 30}}>
        {button('Menu', () => setIsOpen(true))}
        {isOpen && (
          <View style={{position: 'absolute', top: 30, width: 200}}>
            {button('Pick', () => setPicked('Picked'))}
          </View>
        )}
      </View>
      {button('Covered', () => setPicked('Wrong'))}
      {button(picked, () => {})}
      <ScrollView stickyHeaderIndices={[0]} style={{height: 90, flexGrow: 0}}>
        {['Title', 'One', 'Two', 'Three', 'Four', 'Five', 'Six'].map(name => (
          <Text key={name} style={{height: 30}}>
            {name}
          </Text>
        ))}
      </ScrollView>
    </View>
  );
}

// Rows in the order they were made in, like those of lists that place them on their own. React
// Native leaves such views out, and only has what's in them.
function Placed() {
  const row = (name, top) => (
    <View key={name} onLayout={() => {}} style={{position: 'absolute', top}}>
      <Text>{name}</Text>
      <Pressable role="button" aria-label={`Open ${name}`} style={{height: 10}} />
    </View>
  );
  return (
    <View style={{flex: 1}}>
      <Text>Title</Text>
      <View style={{height: 90}}>{[row('Three', 60), row('One', 0), row('Two', 30)]}</View>
      <Text>End</Text>
    </View>
  );
}

const MESSAGES = Array.from({length: 40}, (_, index) => index + 1);

function Conversation() {
  const [messages, setMessages] = useState(MESSAGES);
  return (
    <View style={{flex: 1}}>
      <Pressable role="button" onPress={() => setMessages([...messages, messages.length + 1])}>
        <Text>Add</Text>
      </Pressable>
      <LegendList
        role="list"
        accessibilityLabel="Messages"
        data={messages}
        estimatedItemSize={40}
        initialScrollAtEnd
        maintainScrollAtEnd
        maintainVisibleContentPosition
        keyExtractor={String}
        renderItem={({item}) => (
          <View style={{width: '100%', maxWidth: 150, alignSelf: 'center'}}>
            <Text>{`Message ${item}`}</Text>
            <Text style={{height: 10 + (item % 3) * 10}}>{`Answer ${item}`}</Text>
          </View>
        )}
        style={{flex: 1}}
      />
    </View>
  );
}

// Says what was done with it last. The parts of the list can only be seen by scrolling.
function Assisted() {
  const [last, setLast] = useState('Nothing');
  const [volume, setVolume] = useState(5);
  const title = useRef(null);
  const field = useRef(null);
  const step = event => setVolume(volume + (event.nativeEvent.actionName === 'increment' ? 1 : -1));
  return (
    <View style={{flex: 1}}>
      <Text>{last}</Text>
      <Pressable role="button" onPress={() => setLast('Pressed')}>
        <Text>Press</Text>
      </Pressable>
      <Pressable role="button" disabled onPress={() => setLast('Wrong')}>
        <Text>Disabled</Text>
      </Pressable>
      <View accessible aria-label="Tap" onAccessibilityTap={() => setLast('Tapped')} />
      <Pressable
        role="button"
        accessibilityActions={[{name: 'activate'}]}
        onAccessibilityAction={event => setLast(event.nativeEvent.actionName)}
        onPress={() => setLast('Wrong')}>
        <Text>Activate</Text>
      </Pressable>
      <View
        role="slider"
        aria-label="Volume"
        aria-valuenow={volume}
        accessibilityActions={[{name: 'increment'}, {name: 'decrement'}]}
        onAccessibilityAction={step}
      />
      <Text onPress={() => setLast('Text')}>
        Read{' '}
        <Text onPress={() => setLast('Terms')}>
          the <Text style={{fontWeight: 'bold'}}>full</Text> terms
        </Text>
        <Text role="button" onPress={() => setLast('Help')}>
          Help
        </Text>
      </Text>
      <Pressable
        role="button"
        onPress={() => AccessibilityInfo.sendAccessibilityEvent(title.current, 'focus')}>
        <Text>To title</Text>
      </Pressable>
      <Pressable
        role="button"
        onPress={() => AccessibilityInfo.setAccessibilityFocus(findNodeHandle(field.current))}>
        <Text>To field</Text>
      </Pressable>
      <ScrollView style={{height: 50, flexGrow: 0}}>
        <TextInput ref={field} aria-label="Field" onFocus={() => setLast('Focused')} style={{height: 50}} />
        <Text ref={title} role="heading" style={{height: 50}}>
          Title
        </Text>
        <Pressable role="button" onFocus={() => setLast('After')} style={{height: 50}}>
          <Text>Next</Text>
        </Pressable>
      </ScrollView>
    </View>
  );
}

function AssistedText() {
  const [message, setMessage] = useState('');
  const [selection, setSelection] = useState('none');
  const select = ({nativeEvent: {selection}}) => setSelection(`${selection.start} to ${selection.end}`);
  return (
    <View style={{flex: 1}}>
      <Text selectable style={{width: 80}}>
        Hello big world{'\n'}Bye
      </Text>
      <TextInput
        aria-label="Message"
        multiline
        maxLength={20}
        onChangeText={setMessage}
        onSelectionChange={select}
        style={{height: 60}}
      />
      <TextInput aria-label="Secret" secureTextEntry defaultValue="hunter2" />
      <TextInput aria-label="Fixed" editable={false} defaultValue="Locked" />
      <Text>Typed {message}</Text>
      <Text>Selected {selection}</Text>
    </View>
  );
}

// It's green while there are assistive tools.
function Announcing() {
  const [isAssisted, setAssisted] = useState(false);
  useEffect(() => {
    AccessibilityInfo.isScreenReaderEnabled().then(setAssisted);
    AccessibilityInfo.addEventListener('screenReaderChanged', setAssisted);
  }, []);
  return (
    <View style={{flex: 1, backgroundColor: isAssisted ? '#00ff00' : '#ff0000'}}>
      <Pressable role="button" onPress={() => AccessibilityInfo.announceForAccessibility('Saved')}>
        <Text>Save</Text>
      </Pressable>
    </View>
  );
}

function ToldModal() {
  return (
    <View>
      <Text>Behind</Text>
      <Modal>
        <Text>In front</Text>
      </Modal>
    </View>
  );
}

// The button opens another window, whose button says that it was pressed.
function ToldWindows() {
  const [isOpen, setIsOpen] = useState(false);
  const [text, setText] = useState('Not sent');
  const send = () => {
    setText('Sent');
    AccessibilityInfo.announceForAccessibility('Done');
  };
  return (
    <View>
      <Pressable role="button" aria-label="Open" onPress={() => setIsOpen(true)} style={button} />
      {isOpen && (
        <Window title="Other" width={200} height={100}>
          <Pressable role="button" aria-label="Send" onPress={send} style={button} />
          <Text>{text}</Text>
        </Window>
      )}
    </View>
  );
}

const button = {width: 50, height: 50};

AppRegistry.registerComponent('ToldWindows', () => ToldWindows);
AppRegistry.registerComponent('ToldModal', () => ToldModal);
AppRegistry.registerComponent('Announcing', () => Announcing);
AppRegistry.registerComponent('Accessible', () => Accessible);
AppRegistry.registerComponent('AccessibleDialog', () => AccessibleDialog);
AppRegistry.registerComponent('Raised', () => Raised);
AppRegistry.registerComponent('Placed', () => Placed);
AppRegistry.registerComponent('Conversation', () => Conversation);
AppRegistry.registerComponent('Assisted', () => Assisted);
AppRegistry.registerComponent('AssistedText', () => AssistedText);
