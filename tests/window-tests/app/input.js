import {Component, useRef, useState} from 'react';
import {AppRegistry, Pressable, ScrollView, StyleSheet, Text, View} from 'react-native';
import {useShortcut} from 'thinpane';

import {styles} from './styles';

// A link that wraps, in text that turns blue when pressed anywhere else.
function LinkInText() {
  const [linkColor, setLinkColor] = useState('#ff0000');
  const [color, setColor] = useState('#ffff00');
  return (
    <View style={styles.window}>
      <Text
        onPress={() => setColor('#0000ff')}
        style={{width: 100, fontSize: 20, lineHeight: 30, color: '#ffffff', backgroundColor: color}}>
        Go to{' '}
        <Text onPress={() => setLinkColor('#00ff00')} style={{backgroundColor: linkColor}}>
          the website
        </Text>
      </Text>
    </View>
  );
}

// Buttons in a list, which are green while hovered. The first goes when pressed. A
// right click turns the background blue.
function HoveredButtons() {
  const [isGone, setGone] = useState(false);
  const [color, setColor] = useState('#ffffff');
  return (
    <ScrollView
      style={{backgroundColor: color}}
      onPointerDown={event => event.nativeEvent.button === 2 && setColor('#0000ff')}>
      {!isGone && <HoveredButton onPress={() => setGone(true)} />}
      <HoveredButton />
      <HoveredButton />
      <HoveredButton />
    </ScrollView>
  );
}

function HoveredButton({onPress}) {
  const [isHovered, setHovered] = useState(false);
  return (
    <Pressable
      onHoverIn={() => setHovered(true)}
      onHoverOut={() => setHovered(false)}
      onPress={onPress}
      style={{width: 100, height: 100, backgroundColor: isHovered ? '#00ff00' : '#ff0000'}}
    />
  );
}

// Tab goes on to other rows, which get under the mouse without it moving. The bar is as long as
// how often rows were entered, and the one under it as how often the mouse moved.
function StillMouse() {
  const [page, setPage] = useState(0);
  const [entered, setEntered] = useState(0);
  const [moved, setMoved] = useState(0);
  useShortcut('Tab', () => setPage(page + 1));
  return (
    <>
      {[0, 1].map(row => (
        <View
          key={`${page} ${row}`}
          onPointerEnter={() => setEntered(old => old + 1)}
          onPointerMove={() => setMoved(old => old + 1)}
          style={{height: 50, backgroundColor: page % 2 ? '#ffff00' : '#0000ff'}}
        />
      ))}
      <View style={{width: 20 * entered, height: 50, backgroundColor: '#ff0000'}} />
      <View style={{width: 20 * moved, height: 50, backgroundColor: '#00ff00'}} />
    </>
  );
}

// Four squares in a row, in a view with a cursor. The first uses that one, and the
// last changes its own when pressed.
function Cursors() {
  const [isPressed, setPressed] = useState(false);
  const square = {width: 50, height: 50, backgroundColor: '#ff0000'};
  return (
    <View style={{cursor: 'pointer', flexDirection: 'row', alignSelf: 'flex-start'}}>
      <View style={square} />
      <Text style={[square, {cursor: 'text'}]}>text</Text>
      <View style={[square, {cursor: 'none'}]} />
      <Pressable
        onPressIn={() => setPressed(true)}
        style={[square, {cursor: isPressed ? 'grabbing' : 'nesw-resize'}]}
      />
    </View>
  );
}

// A link that wraps, in text with and without `selectable`. Its last word has two parts: one
// without a cursor, and one with another. A blue square is in it too. Pressing it changes its
// cursor.
function LinkCursors({selectable}) {
  const [isPressed, setPressed] = useState(false);
  return (
    <View style={styles.window}>
      <Text selectable={selectable} style={{width: 100, fontSize: 20, lineHeight: 30}}>
        Go to{' '}
        <Text
          onPress={() => setPressed(true)}
          style={{cursor: isPressed ? 'progress' : 'pointer'}}>
          the <Text style={{color: '#ff0000'}}>web</Text>
          <Text style={{cursor: 'help'}}>site</Text>
          <View style={{width: 20, height: 20, backgroundColor: '#0000ff'}} />
        </Text>
      </Text>
    </View>
  );
}

// Buttons that are green while focused, and blue once pressed. The keyboard skips two
// of them. The last is further down, and pressing it focuses the first.
function FocusedButtons() {
  const first = useRef(null);
  return (
    <ScrollView>
      <FocusedButton ref={first} />
      <FocusedButton disabled />
      <View style={{display: 'none'}}>
        <FocusedButton />
      </View>
      <FocusedButton style={{borderRadius: 15}} />
      <View style={{height: 300}} />
      <FocusedButton onPress={() => first.current.focus()} />
    </ScrollView>
  );
}

export function FocusedButton({onPress, style, ...props}) {
  const [color, setColor] = useState('#ff0000');
  return (
    <Pressable
      {...props}
      onFocus={() => setColor('#00ff00')}
      onBlur={() => setColor('#ff0000')}
      onPress={onPress ?? (() => setColor('#0000ff'))}
      style={[{width: 100, height: 50, backgroundColor: color}, style]}
    />
  );
}

// From top to bottom: how often Ctrl+K was pressed, which stops at 3 and goes back
// with Escape, a button that's green once it hears K itself, a dialog that opens with ?
// and closes with Escape, and whether a misspelled shortcut fails.
function Shortcuts() {
  const [count, setCount] = useState(0);
  const [isOpen, setIsOpen] = useState(false);
  const [color, setColor] = useState('#0000ff');
  useShortcut('Mod+K', count < 3 ? () => setCount(count + 1) : null);
  useShortcut('?', () => setIsOpen(true));
  useShortcut('Escape', () => setCount(0));
  return (
    <View>
      <View style={{width: 50 * count, height: 50, backgroundColor: '#ff0000'}} />
      <Pressable
        onKeyDown={event => event.nativeEvent.key === 'k' && setColor('#00ff00')}
        style={{height: 50, backgroundColor: color}}
      />
      <View style={{height: 50}}>{isOpen && <Dialog close={() => setIsOpen(false)} />}</View>
      <ErrorColor message="`Ctl+K` isn't a shortcut: `Ctl` isn't Mod, Ctrl, Alt, Shift or Meta">
        <Misspelled />
      </ErrorColor>
    </View>
  );
}

function Dialog({close}) {
  useShortcut('Escape', close);
  return <View style={{height: 50, backgroundColor: '#ffff00'}} />;
}

function Misspelled() {
  useShortcut('Ctl+K', () => {});
}

// Green if what's inside failed with a message.
class ErrorColor extends Component {
  state = {};

  static getDerivedStateFromError(error) {
    return {error};
  }

  render() {
    const {children, message} = this.props;
    const {error} = this.state;
    if (!error) {
      return children;
    }
    const color = error.message === message ? '#00ff00' : '#ff0000';
    return <View style={{height: 50, backgroundColor: color}} />;
  }
}

// A button that's half cut off, in front of another that fills the window. Both
// change color once pressed.
function ClippedButton() {
  const [pressed, setPressed] = useState({});
  const button = (name, style) => (
    <Pressable
      onPress={() => setPressed({...pressed, [name]: true})}
      style={[style, {backgroundColor: pressed[name] ? '#00ff00' : '#ff0000'}]}
    />
  );
  return (
    <View style={styles.window}>
      {button('behind', StyleSheet.absoluteFill)}
      <View style={{width: 100, height: 100, overflow: 'hidden'}}>
        {button('front', {width: 200, height: 100})}
      </View>
    </View>
  );
}

// A long button that's turned upright. It's red until it's pressed in its right
// half, which is at the bottom.
function TurnedButton() {
  const [pressed, setPressed] = useState(false);
  return (
    <View style={[styles.window, {alignItems: 'center', justifyContent: 'center'}]}>
      <Pressable
        onPress={event => setPressed(event.nativeEvent.locationX > 100)}
        style={{
          width: 160,
          height: 40,
          transform: [{rotate: '90deg'}],
          backgroundColor: pressed ? '#00ff00' : '#ff0000',
        }}
      />
    </View>
  );
}

AppRegistry.registerComponent('ClippedButton', () => ClippedButton);
AppRegistry.registerComponent('Cursors', () => Cursors);
AppRegistry.registerComponent('LinkCursors', () => LinkCursors);
AppRegistry.registerComponent('LinkInText', () => LinkInText);
AppRegistry.registerComponent('SelectableLinkCursors', () => () => <LinkCursors selectable />);
AppRegistry.registerComponent('FocusedButtons', () => FocusedButtons);
AppRegistry.registerComponent('HoveredButtons', () => HoveredButtons);
AppRegistry.registerComponent('StillMouse', () => StillMouse);
// The bar gets longer with each press, by what was drawn before it. Drawing takes a while.
function QuickPresses() {
  const [count, setCount] = useState(0);
  useShortcut('ArrowDown', () => setCount(count + 1));
  const end = Date.now() + 20;
  while (Date.now() < end);
  return <View style={{width: 10 + 20 * count, height: 50, backgroundColor: '#0000ff'}} />;
}

AppRegistry.registerComponent('QuickPresses', () => QuickPresses);
AppRegistry.registerComponent('Shortcuts', () => Shortcuts);
AppRegistry.registerComponent('TurnedButton', () => TurnedButton);
