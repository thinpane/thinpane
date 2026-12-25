// The apps the tests in tests/ open, one for each.

import {Component, useEffect, useRef, useState} from 'react';
import {
  AccessibilityInfo,
  ActivityIndicator,
  Alert,
  Animated,
  Appearance,
  AppRegistry,
  AppState,
  findNodeHandle,
  FlatList,
  Image,
  ImageBackground,
  Linking,
  Modal,
  Pressable,
  ScrollView,
  SectionList,
  StyleSheet,
  Switch,
  Text,
  TextInput,
  useAnimatedValue,
  useColorScheme,
  View,
  Clipboard,
} from 'react-native';
import {useShortcut} from 'thinpane';

// Two pairs of overlapping boxes. The red one is first in both, but in the pair
// on the right it's raised.
function Stacking() {
  const pair = zIndex => (
    <View style={styles.pair}>
      <View style={[styles.box, styles.red, {zIndex}]} />
      <View style={[styles.box, styles.blue]} />
    </View>
  );
  return (
    <View style={styles.window}>
      {pair(undefined)}
      {pair(1)}
    </View>
  );
}

// Fills the window with the color that the server at `global.server` answers with.
function Fetching() {
  const [backgroundColor, setColor] = useState('#ffffff');
  useEffect(() => {
    fetch(global.server)
      .then(response => response.json())
      .then(({color}) => setColor(color));
  }, []);
  return <View style={{flex: 1, backgroundColor}} />;
}

// Blue in dark mode and red in light mode, which a click chooses.
function ColorScheme() {
  const backgroundColor = useColorScheme() === 'dark' ? '#0000ff' : '#ff0000';
  return (
    <Pressable
      onPress={() => Appearance.setColorScheme('light')}
      style={{flex: 1, backgroundColor}}
    />
  );
}

// Blue at first, green when it gets the keyboard, and red when it loses it.
function Focus() {
  const [backgroundColor, setColor] = useState('#0000ff');
  useEffect(() => {
    AppState.addEventListener('focus', () => setColor('#00ff00'));
    AppState.addEventListener('blur', () => setColor('#ff0000'));
  }, []);
  return <View style={{flex: 1, backgroundColor}} />;
}

// Three blue buttons side by side, that turn green if their link can be opened, and red
// if not. The last only asks.
function Links() {
  const [colors, setColors] = useState(['#0000ff', '#0000ff', '#0000ff']);
  const actions = [
    () => Linking.openURL('https://example.org/a b').then(() => true),
    () => Linking.openURL('missing:a').then(() => true),
    () => Linking.canOpenURL('mailto:'),
  ];
  const press = async pressed => {
    const isGreen = await actions[pressed]().catch(() => false);
    const color = isGreen ? '#00ff00' : '#ff0000';
    setColors(old => old.map((other, index) => (index === pressed ? color : other)));
  };
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      {colors.map((backgroundColor, index) => (
        <Pressable key={index} onPress={() => press(index)} style={{flex: 1, backgroundColor}} />
      ))}
    </View>
  );
}

// Each is 80 by 80, and 20 from the others.
function Borders() {
  const colors = {
    borderTopColor: '#ff0000',
    borderRightColor: '#00ff00',
    borderBottomColor: '#0000ff',
    borderLeftColor: '#000000',
  };
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, {borderWidth: 10, borderColor: '#0000ff'}]} />
      <View style={[styles.cell, {borderWidth: 10, ...colors}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 40, ...colors}]} />
      <View style={[styles.cell, {borderBottomWidth: 10, borderRightWidth: 20}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 30, borderLeftWidth: 0}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dashed'}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dotted', borderRadius: 20}]} />
      <View style={[styles.cell, {borderBottomWidth: 5, borderStyle: 'dotted'}]} />
      <View style={[styles.cell, {borderWidth: 8, borderColor: '#0000ff80'}]} />
      <View style={[styles.cell, {borderWidth: 6, borderStyle: 'dotted', ...colors}]} />
      <View style={[styles.cell, {borderWidth: 10, borderColor: 'transparent'}]} />
      <View style={styles.triangle} />
      <View
        style={[styles.cell, {borderWidth: 6, borderRadius: 30, borderStyle: 'dashed', ...colors}]}
      />
      <View
        style={[
          styles.cell,
          {borderWidth: 4, borderBottomWidth: 12, borderRadius: 30, borderStyle: 'dotted'},
        ]}
      />
      <View
        style={[
          styles.cell,
          {borderWidth: 6, borderLeftWidth: 0, borderRadius: 30, borderStyle: 'dashed', ...colors},
        ]}
      />
    </View>
  );
}

function Outlines() {
  const outline = {outlineColor: '#0000ff'};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, outline, {outlineWidth: 5, outlineOffset: 4}]} />
      <View
        style={[styles.cell, outline, {borderRadius: 20, outlineWidth: 3, outlineStyle: 'dashed'}]}
      />
    </View>
  );
}

// A box that reaches out of its parent on all sides but the left.
function Clipping() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.overflowing, child]} />
    </View>
  );
  const clips = {overflow: 'hidden'};
  return (
    <View style={[styles.window, styles.grid]}>
      {cell()}
      {cell(clips)}
      {cell([clips, {borderRadius: 40}])}
      {cell([clips, {borderRadius: 30, borderWidth: 10, borderLeftWidth: 20}])}
      {cell([clips, {borderRadius: 30, opacity: 0.5, outlineWidth: 4}])}
      {cell([clips, {borderRadius: 40}], {
        overflow: 'hidden',
        borderRadius: 20,
        borderWidth: 5,
        borderColor: '#0000ff',
      })}
    </View>
  );
}

// Text with too many lines, cut in each way. The background shows its width.
function CutText() {
  const long = 'The quick brown fox jumps over the lazy dog and runs away';
  const cut = numberOfLines => (
    <View style={styles.texts}>
      {['tail', 'head', 'middle', 'clip'].map(mode => (
        <Text key={mode} numberOfLines={numberOfLines} ellipsizeMode={mode} style={styles.text}>
          {long}
        </Text>
      ))}
      <Text numberOfLines={numberOfLines} style={styles.text}>
        The quick <Text style={styles.large}>brown fox jumps over the lazy</Text> dog
      </Text>
      <Text numberOfLines={numberOfLines} style={styles.text}>
        {'Two\nshort lines'}
      </Text>
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {cut(1)}
      {cut(2)}
    </View>
  );
}

// Every kind of line under and through text.
function TextLines() {
  const lines = textDecorationLine => (
    <View style={styles.texts}>
      {['solid', 'double', 'dotted', 'dashed', 'wavy'].map(textDecorationStyle => (
        <Text
          key={textDecorationStyle}
          style={[styles.heading, {textDecorationLine, textDecorationStyle}]}>
          The{' '}
          <Text style={{fontSize: 30, textDecorationColor: '#ff0000'}}>jumpy</Text>
          {' fox'}
        </Text>
      ))}
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {lines('underline')}
      {lines('underline line-through')}
    </View>
  );
}

// Images and views that sit in lines of text.
function ViewsInText() {
  const box = <View style={[styles.tiny, styles.blue]} />;
  const image = <Image source={SMALL} style={{width: 30, height: 30}} />;
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={styles.text}>
          An image {image} makes its line taller, and {box} fits in one
        </Text>
        <Text style={styles.text}>
          In{' '}
          <Text style={{backgroundColor: '#80ff80', textDecorationLine: 'underline'}}>
            a part {image} with a style
          </Text>
        </Text>
      </View>
      <View style={styles.texts}>
        <Text numberOfLines={1} style={styles.text}>
          {image} Cut text loses {box} what's cut {image}
        </Text>
        <Text style={[styles.text, {textAlign: 'center', width: 180}]}>
          Centered {box}
          {'\n'}
          <View style={[styles.badge, styles.blue]}>
            <Text style={{color: '#ffffff'}}>badge {box} two</Text>
          </View>
        </Text>
      </View>
    </View>
  );
}

// A font that comes with the app, found in both ways, and the system's.
function AppFonts() {
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={[styles.heading, {fontFamily: 'Cantarell-Bold'}]}>By its file</Text>
        <Text style={[styles.heading, {fontFamily: 'Cantarell'}]}>By its family</Text>
        <Text style={styles.heading}>The system's</Text>
      </View>
    </View>
  );
}

// Where text goes in its space, and how it fits.
function TextLayouts() {
  const box = {width: 180, height: 60};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        {['top', 'center', 'bottom'].map(textAlignVertical => (
          <Text key={textAlignVertical} style={[styles.text, box, {textAlignVertical}]}>
            At the {textAlignVertical} <View style={[styles.tiny, styles.blue]} />
          </Text>
        ))}
        <View style={{flexDirection: 'row', alignItems: 'baseline'}}>
          <Text style={[styles.text, styles.large]}>Same</Text>
          <Text style={styles.text}>baseline</Text>
        </View>
      </View>
      <View style={styles.texts}>
        <Text adjustsFontSizeToFit numberOfLines={1} style={[styles.heading, {width: 180}]}>
          Smaller to fit on a line
        </Text>
        <Text adjustsFontSizeToFit style={[styles.heading, box]}>
          Smaller to fit in the height that there is
        </Text>
        <Text style={[styles.text, {width: 180, writingDirection: 'rtl'}]}>To the left!</Text>
        <Text style={[styles.text, {width: 180}]}>Averyveryverylongwordthatdoesntfit</Text>
      </View>
    </View>
  );
}

// The other styles of text, some only on a part.
function TextStyles() {
  const highlight = {backgroundColor: '#80ff80'};
  const shadow = {textShadowColor: '#ff0000', textShadowOffset: {width: 4, height: 4}};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={styles.text}>
          A <Text style={highlight}>part that wraps over two lines</Text> and ends
        </Text>
        <Text style={styles.text}>
          A <Text style={[highlight, styles.large]}>large</Text> part
        </Text>
        <Text style={styles.text}>
          Half{' '}
          <Text style={[highlight, {opacity: 0.5, textDecorationLine: 'underline'}]}>
            see-through
          </Text>
        </Text>
        <Text style={[styles.text, {textTransform: 'uppercase'}]}>
          Upper <Text style={{textTransform: 'lowercase'}}>LOWER</Text>{' '}
          <Text style={{textTransform: 'capitalize'}}>first letters</Text>
        </Text>
      </View>
      <View style={styles.texts}>
        <Text style={[styles.heading, shadow]}>Sharp</Text>
        <Text style={[styles.heading, shadow, {textShadowRadius: 6}]}>Blurred</Text>
        <Text style={[styles.heading, shadow, {textDecorationLine: 'underline'}]}>Underlined</Text>
        <Text style={styles.heading}>1112 0890</Text>
        <Text style={[styles.heading, {fontVariant: ['tabular-nums']}]}>1112 0890</Text>
        <Text style={[styles.heading, {fontVariant: ['oldstyle-nums']}]}>1112 0890</Text>
      </View>
    </View>
  );
}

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

function FocusedButton({onPress, style, ...props}) {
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

// The colors of these fields' checks are green while the text is the expected one.
function Field({wants, change = text => text, style, ...props}) {
  const [value, setValue] = useState('');
  return (
    <View style={{flexDirection: 'row', height: 30}}>
      <TextInput
        {...props}
        value={value}
        onChangeText={text => setValue(change(text))}
        style={[{width: 150, padding: 0, fontSize: 16, backgroundColor: '#ffff00'}, style]}
      />
      <View style={{flex: 1, backgroundColor: value === wants ? '#00ff00' : '#ff0000'}} />
    </View>
  );
}

function ChangedFields() {
  return (
    <>
      <Field wants="ab" change={text => text.replace(/\d/g, '')} />
      <Field wants="AB" change={text => text.toUpperCase()} />
      <Field wants="ab" maxLength={2} />
      <Field wants="" editable={false} />
    </>
  );
}

// Lets the mouse and the keyboard edit "aa bb aa".
function EditedField({wants, ...props}) {
  const [text, setText] = useState('aa bb aa');
  return (
    <>
      <TextInput
        {...props}
        defaultValue="aa bb aa"
        onChangeText={setText}
        style={{height: 50, padding: 0, fontSize: 30, backgroundColor: '#ffff00'}}
      />
      <View style={{height: 50, backgroundColor: text === wants ? '#00ff00' : '#ff0000'}} />
    </>
  );
}

// Text that scrolls, with a link that turns the bar under it green, and a field.
function SelectableText() {
  const [color, setColor] = useState('#ff0000');
  return (
    <>
      <ScrollView style={{height: 100, flexGrow: 0}}>
        <Text selectable style={{fontSize: 20, lineHeight: 25, padding: 5}}>
          one <Text style={{backgroundColor: '#ffff00'}}>two</Text>{' '}
          <View style={{width: 10, height: 10, backgroundColor: '#0000ff'}} /> three{'\n'}
          <Text onPress={() => setColor('#00ff00')}>link to press</Text>
          {'\nfour\nfive\nsix\nseven\neight\nnine\nten'}
        </Text>
      </ScrollView>
      <View style={{height: 50, backgroundColor: color}} />
      <Text style={{height: 25}}>fixed</Text>
      <TextInput defaultValue="field" style={{height: 25, padding: 0}} />
    </>
  );
}

// What starts with @ is larger, blue and on yellow. The bar is as long as the text.
function Mentions() {
  const [text, setText] = useState('a @bb c');
  const mention = {color: '#0000ff', backgroundColor: '#ffff00', fontSize: 30};
  return (
    <>
      <TextInput autoFocus multiline onChangeText={setText} style={{padding: 0, fontSize: 16}}>
        {text.split(/(@\w+)/).map((part, index) => (
          <Text key={index} style={part.startsWith('@') && mention}>
            {part}
          </Text>
        ))}
      </TextInput>
      <View style={{width: text.length * 10, height: 20, backgroundColor: '#ff0000'}} />
    </>
  );
}

// The bar under the fields is as long as the text of the last one that changed. The last
// two buttons use React Native's clipboard, and the last one says whether that works.
function CopiedFields() {
  const [length, setLength] = useState(70);
  const [color, setColor] = useState('#ff0000');
  const field = {
    onChangeText: text => setLength(text.length * 10),
    style: {height: 40, padding: 0, fontSize: 20},
  };
  const check = async () => {
    Clipboard.setString('first');
    Clipboard.setString('é👋');
    setColor((await Clipboard.getString()) === 'é👋' ? '#00ff00' : '#ffff00');
  };
  return (
    <>
      <TextInput {...field} autoFocus multiline defaultValue="one two" />
      <TextInput {...field} />
      <TextInput {...field} secureTextEntry defaultValue="secret" />
      <View style={{width: length, height: 40, backgroundColor: '#0000ff'}} />
      <Pressable
        onPress={async () => setLength((await Clipboard.getString()).length * 10)}
        style={{height: 40, backgroundColor: '#808080'}}
      />
      <Pressable onPress={check} style={{height: 40, backgroundColor: color}} />
    </>
  );
}

// A green bar gets longer with each event that comes in the right order, and red if
// another one does.
function FieldEvents() {
  const expected = [
    'select 0-0',
    'focus',
    'key a',
    'change a',
    'select 1-1',
    'key b',
    'change ab',
    'select 2-2',
    'select 1-2',
    'key Backspace',
    'change a',
    'select 1-1',
    'key Enter',
    'submit a',
    'end a',
    'blur',
  ];
  const [events, setEvents] = useState([]);
  const add = event => setEvents(old => [...old, event]);
  const isRight = events.every((event, index) => event === expected[index]);
  if (!isRight) {
    console.error(`unexpected: ${events.join(', ')}`);
  }
  return (
    <>
      <TextInput
        autoFocus
        onFocus={() => add('focus')}
        onBlur={() => add('blur')}
        onChangeText={text => add(`change ${text}`)}
        onEndEditing={({nativeEvent}) => add(`end ${nativeEvent.text}`)}
        onKeyPress={({nativeEvent}) => add(`key ${nativeEvent.key}`)}
        onSelectionChange={({nativeEvent: {selection}}) =>
          add(`select ${selection.start}-${selection.end}`)
        }
        onSubmitEditing={({nativeEvent}) => add(`submit ${nativeEvent.text}`)}
        style={{height: 50, padding: 0, fontSize: 30}}
      />
      <View
        style={{
          width: events.length * 10,
          height: 50,
          backgroundColor: isRight ? '#00ff00' : '#ff0000',
        }}
      />
    </>
  );
}

// Grows with its text up to 100. The blue view is right below, and as wide as the text
// is long. Enter submits if it says so.
function GrowingField({submits}) {
  const [text, setText] = useState('');
  const [isSubmitted, setSubmitted] = useState(false);
  return (
    <View style={{flex: 1}}>
      <TextInput
        autoFocus
        multiline
        cursorColor="#ff0000"
        submitBehavior={submits ? 'submit' : undefined}
        onChangeText={setText}
        onSubmitEditing={() => setSubmitted(true)}
        style={{maxHeight: 100, padding: 0, fontSize: 20, lineHeight: 25}}
      />
      <View
        style={{
          width: 20 * (text.length + 1),
          height: 25,
          backgroundColor: isSubmitted ? '#00ff00' : '#0000ff',
        }}
      />
    </View>
  );
}

// From top to bottom: a field, and buttons that focus it, blur it, clear it and select
// its first two letters. The bar turns green while it's focused, and is as wide as the
// text is long.
function ControlledField() {
  const field = useRef(null);
  const [isFocused, setIsFocused] = useState(false);
  const [text, setText] = useState('abcd');
  const actions = [
    () => field.current.focus(),
    () => field.current.blur(),
    () => {
      field.current.clear();
      setText('');
    },
    () => field.current.setSelection(0, 2),
  ];
  return (
    <>
      <TextInput
        ref={field}
        defaultValue="abcd"
        onFocus={() => setIsFocused(true)}
        onBlur={() => setIsFocused(false)}
        onChangeText={setText}
        style={{height: 40, padding: 0, fontSize: 20}}
      />
      <View
        style={{
          width: 20 * (text.length + 1),
          height: 20,
          backgroundColor: isFocused ? '#00ff00' : '#ff0000',
        }}
      />
      {actions.map((action, index) => (
        <View key={index} onPointerDown={action} style={{height: 20, backgroundColor: '#0000ff'}} />
      ))}
    </>
  );
}

// The bar is green once the field has "a", and gets longer with each shortcut that ran.
function FieldWithShortcuts() {
  const [text, setText] = useState('');
  const [count, setCount] = useState(1);
  useShortcut('A', () => setCount(old => old + 10));
  useShortcut('Mod+K', () => setCount(old => old + 1));
  useShortcut('Escape', () => setCount(old => old + 2));
  return (
    <>
      <TextInput autoFocus onChangeText={setText} style={{height: 50, padding: 0, fontSize: 30}} />
      <View
        style={{
          width: 20 * count,
          height: 50,
          backgroundColor: text === 'a' ? '#00ff00' : '#ff0000',
        }}
      />
    </>
  );
}

function TextInputs() {
  const style = {borderWidth: 1, padding: 4, fontSize: 16, color: '#204080'};
  const long = 'A text that is too long for it';
  return (
    <View style={{padding: 10, gap: 8}}>
      <TextInput placeholder="Placeholder" style={style} />
      <TextInput placeholder="Placeholder" placeholderTextColor="#ff0000" style={style} />
      <TextInput style={style} />
      <TextInput defaultValue={long} style={style} />
      <TextInput defaultValue="centered" style={[style, {height: 40, textAlign: 'center'}]} />
      <TextInput defaultValue="right" style={[style, {textAlign: 'right'}]} />
      <TextInput defaultValue="secret" secureTextEntry style={style} />
      <TextInput defaultValue={`${long}\n`} multiline style={style} />
      <TextInput defaultValue={`${long}, or is it?`} multiline style={[style, {height: 40}]} />
    </View>
  );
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

const RAINBOW = ['#ff0000', '#ffaa00', '#ffff00', '#00ff00', '#00aaff', '#0000ff', '#aa00ff'];

// On the left a vertical ScrollView with another inside, and on the right a
// horizontal one, with a border, round corners and a button at the end.
function Scrolling() {
  const [pressed, setPressed] = useState(false);
  const boxes = style =>
    RAINBOW.map(color => <View key={color} style={[style, {backgroundColor: color}]} />);
  return (
    <View style={[styles.window, {flexDirection: 'row', gap: 20, padding: 20}]}>
      <ScrollView style={styles.scrollView}>
        <ScrollView style={{height: 100, margin: 10}}>{boxes({height: 30})}</ScrollView>
        {boxes({height: 40, marginHorizontal: 20})}
      </ScrollView>
      <ScrollView horizontal style={[styles.scrollView, {borderWidth: 10, borderRadius: 40}]}>
        {boxes({width: 50})}
        <Pressable
          onPress={() => setPressed(true)}
          style={{width: 100, backgroundColor: pressed ? '#ffffff' : '#808080'}}
        />
      </ScrollView>
    </View>
  );
}

// The button first adds two gray rows before the others, which stay in place,
// and then scrolls to them. It's green once the app knows that the view scrolled
// by as much as was added.
function History() {
  const scrollView = useRef(null);
  const [rows, setRows] = useState(RAINBOW);
  const [offset, setOffset] = useState(60);
  const onPress = () =>
    rows === RAINBOW
      ? setRows(['#808080', '#c0c0c0', ...RAINBOW])
      : scrollView.current.scrollTo({y: 0});
  return (
    <View style={[styles.window, {flexDirection: 'row', gap: 20, padding: 20}]}>
      <ScrollView
        ref={scrollView}
        contentOffset={{x: 0, y: 60}}
        maintainVisibleContentPosition={{minIndexForVisible: 0}}
        onScroll={event => setOffset(event.nativeEvent.contentOffset.y)}
        style={styles.scrollView}>
        {rows.map(color => (
          <View key={color} style={{height: 40, backgroundColor: color}} />
        ))}
      </ScrollView>
      <Pressable
        onPress={onPress}
        style={{width: 100, backgroundColor: offset === 140 ? '#00ff00' : '#0000ff'}}
      />
    </View>
  );
}

// Lists of colors: with a header, a footer and separators, the same upside down,
// horizontal, in columns, and empty.
function Lists() {
  const box = (width, height, backgroundColor) => <View style={{width, height, backgroundColor}} />;
  const around = {
    ListHeaderComponent: box(100, 20, '#000000'),
    ListFooterComponent: box(100, 10, '#808080'),
  };
  const list = props => (
    <FlatList
      data={RAINBOW}
      keyExtractor={color => color}
      renderItem={({item}) => box(100, 20, item)}
      style={styles.list}
      {...props}
    />
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {list({...around, ItemSeparatorComponent: () => box(100, 5, '#ffffff')})}
      {list({...around, inverted: true})}
      {list({horizontal: true, renderItem: ({item}) => box(20, 60, item)})}
      {list({horizontal: true, inverted: true, renderItem: ({item}) => box(20, 60, item)})}
      {list({numColumns: 3, renderItem: ({item}) => box(30, 30, item)})}
      {list({...around, data: [], ListEmptyComponent: box(50, 50, '#ff0000')})}
    </View>
  );
}

// The tests read which row is where from its color.
const rowColor = index => `rgb(${index % 256}, ${Math.floor(index / 256)}, 200)`;

const MANY = Array.from({length: 10000}, (_, index) => index);

// 10,000 rows, with a button to go to the middle and another to the end. On the
// right is the color of the first row that the list says is visible.
function LongList() {
  const list = useRef(null);
  const [first, setFirst] = useState(0);
  const button = (color, onPress) => (
    <Pressable onPress={onPress} style={{width: 50, backgroundColor: color}} />
  );
  return (
    <View style={styles.window}>
      <FlatList
        ref={list}
        data={MANY}
        getItemLayout={(_, index) => ({index, length: 20, offset: 20 * index})}
        keyExtractor={String}
        onViewableItemsChanged={({viewableItems}) => setFirst(viewableItems[0]?.index ?? 0)}
        renderItem={({item}) => <View style={{height: 20, backgroundColor: rowColor(item)}} />}
        style={styles.rows}
      />
      {button('#00ff00', () => list.current.scrollToIndex({index: 5000, viewPosition: 0.5}))}
      {button('#ff0000', () => list.current.scrollToEnd())}
      <View style={{width: 50, backgroundColor: rowColor(first)}} />
    </View>
  );
}

// Messages of different heights, the newest at the bottom. More older ones are
// added when scrolling to the top. The button adds a new one, and has its color.
function Messages() {
  const [messages, setMessages] = useState(() => MANY.slice(981, 1001).reverse());
  const addOlder = () =>
    setMessages(messages => {
      const oldest = messages.at(-1);
      return [...messages, ...MANY.slice(oldest - 20, oldest).reverse()];
    });
  return (
    <View style={styles.window}>
      <FlatList
        inverted
        data={messages}
        keyExtractor={String}
        maintainVisibleContentPosition={{minIndexForVisible: 0}}
        onEndReached={addOlder}
        renderItem={({item}) => (
          <View style={{height: 20 + 10 * (item % 3), backgroundColor: rowColor(item)}} />
        )}
        style={styles.rows}
      />
      <Pressable
        onPress={() => setMessages(messages => [messages[0] + 1, ...messages])}
        style={{width: 50, backgroundColor: rowColor(messages[0])}}
      />
    </View>
  );
}

// The bar at the bottom moves the button to the right, while JavaScript is busy.
// It turns green once JavaScript knows that the button is there.
function MovingButton() {
  const x = useAnimatedValue(0);
  const [arrived, setArrived] = useState(false);
  const [pressed, setPressed] = useState(false);
  const move = () => {
    Animated.timing(x, {toValue: 150, duration: 300, useNativeDriver: true}).start(result =>
      setArrived(result.finished),
    );
    setTimeout(() => {
      const end = Date.now() + 1000;
      while (Date.now() < end);
    }, 50);
  };
  return (
    <View style={[styles.window, {flexDirection: 'column'}]}>
      <Animated.View style={{transform: [{translateX: x}]}}>
        <Pressable
          onPress={() => setPressed(true)}
          style={{width: 50, height: 50, backgroundColor: pressed ? '#0000ff' : '#ff0000'}}
        />
      </Animated.View>
      <Pressable
        onPress={move}
        style={{flex: 1, backgroundColor: arrived ? '#00ff00' : '#000000'}}
      />
    </View>
  );
}

// Boxes that all change in a different way. The black one says that they have.
function Animations() {
  const [done, setDone] = useState(false);
  const progress = useAnimatedValue(0);
  const jump = useAnimatedValue(0);
  const fromJavaScript = useAnimatedValue(20);
  useEffect(() => {
    const config = {toValue: 1, useNativeDriver: true};
    Animated.sequence([
      Animated.timing(progress, {...config, duration: 200}),
      Animated.spring(jump, {...config, stiffness: 500, damping: 30}),
      Animated.timing(fromJavaScript, {toValue: 50, duration: 100, useNativeDriver: false}),
    ]).start(() => setDone(true));
  }, [progress, jump, fromJavaScript]);
  const to = (from, to) => progress.interpolate({inputRange: [0, 1], outputRange: [from, to]});
  const box = style => <Animated.View style={[{width: 20, height: 20}, style]} />;
  return (
    <View style={styles.window}>
      {box({backgroundColor: '#000000', opacity: to(1, 0)})}
      {box({backgroundColor: to('#ff0000', '#0000ff')})}
      {box({backgroundColor: '#ff0000', width: to(20, 60)})}
      {box({backgroundColor: '#00ff00', transform: [{translateY: Animated.multiply(jump, 50)}]})}
      {box({backgroundColor: done ? '#000000' : '#808080'})}
      {box({backgroundColor: '#0000ff', height: fromJavaScript})}
    </View>
  );
}

// A blue bar that stays at the top by moving as much as the content scrolls. It's
// rendered all the time meanwhile.
function PinnedBar() {
  const y = useAnimatedValue(0);
  const [count, setCount] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setCount(count => count + 1), 3);
    return () => clearInterval(timer);
  }, []);
  return (
    <Animated.ScrollView
      onScroll={Animated.event([{nativeEvent: {contentOffset: {y}}}], {useNativeDriver: true})}>
      <Animated.View
        style={{
          width: 100 + (count % 2),
          height: 20,
          zIndex: 1,
          backgroundColor: '#0000ff',
          transform: [{translateY: y}],
        }}
      />
      {MANY.slice(0, 200).map(index => (
        <View key={index} style={{height: 20, backgroundColor: rowColor(index)}} />
      ))}
    </Animated.ScrollView>
  );
}

// Sections of five rows, with headers that stick.
const sections = Array.from({length: 200}, (_, section) => ({
  color: `rgb(${section}, 100, 0)`,
  data: MANY.slice(section * 5, section * 5 + 5),
}));

function Sections({inverted}) {
  return (
    <SectionList
      inverted={inverted}
      keyExtractor={String}
      renderItem={({item}) => <View style={{height: 20, backgroundColor: rowColor(item)}} />}
      renderSectionHeader={({section}) => (
        <View style={{height: 20, backgroundColor: section.color}} />
      )}
      sections={sections}
      stickySectionHeadersEnabled
    />
  );
}

// Changes color after a few frames, in which nothing else changes.
function Waiting() {
  const [done, setDone] = useState(false);
  useEffect(() => {
    let frames = 0;
    const wait = () => (++frames < 10 ? requestAnimationFrame(wait) : setDone(true));
    requestAnimationFrame(wait);
  }, []);
  return <View style={[styles.window, {backgroundColor: done ? '#00ff00' : '#ff0000'}]} />;
}

// The same view with a child that sticks out, changed in different ways.
function Filters() {
  const shadow = {dropShadow: {offsetX: 8, offsetY: 8, standardDeviation: 3, color: '#0000ff'}};
  const cell = (filter, style) => (
    <View style={[styles.filtered, {filter}, style]}>
      <View style={[styles.corner, {top: 40, left: 50, borderRadius: 15}]} />
    </View>
  );
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 30}]}>
      {cell([])}
      {cell([{blur: 4}])}
      {cell([{brightness: 0.5}])}
      {cell([{contrast: 2}])}
      {cell([{grayscale: 1}])}
      {cell([{hueRotate: '90deg'}])}
      {cell([{invert: 1}])}
      {cell([{opacity: 0.5}])}
      {cell([{saturate: 0.3}])}
      {cell([{sepia: 1}])}
      {cell([shadow])}
      {cell([shadow, {grayscale: 1}])}
      {cell([{grayscale: 1}, shadow])}
      {cell([shadow], {opacity: 0.5})}
      {cell('blur(2px) invert(100%)')}
      {cell([shadow], {transform: [{rotate: '45deg'}]})}
      <View style={{width: 70, height: 60, overflow: 'hidden', borderRadius: 20}}>
        {cell([shadow])}
      </View>
    </View>
  );
}

// Each view turns around its middle, and has a red box in its top left corner.
function Transforms() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.corner, child]} />
    </View>
  );
  const flipped = {transform: [{rotateY: '180deg'}]};
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell({transform: [{translateX: 10}, {translateY: '-25%'}]})}
      {cell({transform: [{scale: 1.25}, {scaleX: -1}]})}
      {cell({transform: [{rotate: '30deg'}], borderWidth: 5, borderRadius: 20})}
      {cell({transform: [{skewX: '20deg'}]})}
      {cell({transform: [{rotate: '45deg'}], transformOrigin: 'top left'})}
      {cell({transform: [{rotate: '30deg'}], overflow: 'hidden'}, {left: -10, top: -10})}
      {cell({transform: [{rotate: '30deg'}], opacity: 0.5}, {transform: [{rotate: '-30deg'}]})}
      {cell(flipped)}
      {cell({backfaceVisibility: 'hidden', transform: [{scaleX: -1}]})}
      {cell([flipped, {backfaceVisibility: 'hidden'}])}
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

function Shadows() {
  const cell = (boxShadow, style) => <View style={[styles.cell, {boxShadow}, style]} />;
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell('10px 10px #0000ff')}
      {cell('0 5px 20px black')}
      {cell('0 0 0 10px #0000ff', {borderRadius: 20})}
      {cell('0 0 15px 5px #0000ff', {borderRadius: 40})}
      {cell('inset 10px 10px #0000ff', {borderWidth: 5, borderRadius: 20})}
      {cell('inset 0 0 20px black')}
      {cell('-8px -8px #ff0000, 8px 8px #0000ff, 0 0 0 12px #00ff00')}
      {cell('15px 15px 10px black', {backgroundColor: '#ffff0080'})}
      {cell('0 0 10px black', {transform: [{rotate: '30deg'}]})}
      {cell('10px 10px #0000ff', {opacity: 0.5})}
    </View>
  );
}

function Gradients() {
  const cell = (backgroundImage, style) => (
    <View style={[styles.cell, {width: 100, backgroundImage}, style]} />
  );
  const dot = 'radial-gradient(circle, red 5px, transparent 6px)';
  return (
    <View style={[styles.window, styles.grid]}>
      {cell('linear-gradient(red, blue)')}
      {cell('linear-gradient(45deg, red, blue)')}
      {cell('linear-gradient(to top left, red 50%, blue 50%)')}
      {cell('linear-gradient(to right, red, yellow 20px, lime, blue 90%)')}
      {cell('linear-gradient(to right, red -50%, 0%, blue 150%)')}
      {cell('linear-gradient(to right, #ff0000, transparent)', {borderRadius: 40})}
      {cell('radial-gradient(red, blue)')}
      {cell('radial-gradient(circle closest-side, red 50%, blue)')}
      {cell('radial-gradient(circle at 20px 20px, red -20px, blue 60px)')}
      {cell('radial-gradient(closest-side at top left, red, blue)')}
      {cell('radial-gradient(40px 20px at right 30px bottom 20px, red, blue)')}
      {cell(`${dot}, linear-gradient(white, blue)`, {backgroundSize: '20px 20px, auto'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'space'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'round'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'repeat-x'})}
      {cell(dot, {
        backgroundSize: '30px 30px',
        backgroundRepeat: 'no-repeat',
        backgroundPosition: 'right 10px bottom',
      })}
      {cell('linear-gradient(to right, red, blue)', {borderWidth: 10, borderColor: '#00000040'})}
    </View>
  );
}

// Each has a box with half of a gradient over it, in a different mode.
function Blending() {
  const modes = [
    'normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn',
    'hard-light', 'soft-light', 'difference', 'exclusion', 'hue', 'saturation', 'color',
    'luminosity', 'plus-lighter',
  ];
  const cell = (mixBlendMode, style) => (
    <View key={mixBlendMode} style={[styles.cell, {backgroundColor: '#a06030'}, style]}>
      <View style={[styles.blended, {mixBlendMode}]} />
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {modes.map(mode => cell(mode))}
      <View style={[styles.cell, {backgroundColor: '#a06030'}]}>
        <View style={{isolation: 'isolate'}}>
          <View style={[styles.blended, {mixBlendMode: 'multiply'}]} />
        </View>
      </View>
    </View>
  );
}

const SMALL = require('./images/small.png');
const LARGE = require('./images/large.jpg');
const FADED = require('./images/faded.png');
// Two by two pixels.
const TINY = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGN4YGBgsMCAwSDgwYcDCgAjXgVxCAUAPgAAAABJRU5ErkJggg==';

// The first two rows show each way to resize an image that's smaller than its view
// and one that's larger. In the last, the first has a border and padding, and the
// last is missing.
function Images() {
  const modes = ['cover', 'contain', 'stretch', 'center', 'repeat', 'none'];
  return (
    <View style={[styles.window, styles.grid]}>
      {[SMALL, LARGE].map(source =>
        modes.map(mode => (
          <Image key={`${source} ${mode}`} source={source} resizeMode={mode} style={styles.image} />
        )),
      )}
      <Image source={LARGE} style={[styles.image, styles.framed]} />
      <Image source={LARGE} style={[styles.image, {borderRadius: 40, opacity: 0.5}]} />
      <Image source={FADED} style={styles.image} />
      <Image source={{uri: TINY}} style={styles.image} />
      <Image source={SMALL} style={[styles.image, {transform: [{rotate: '30deg'}]}]} />
      <Image source={{uri: 'file:///missing.png'}} style={styles.image} />
    </View>
  );
}

// Tinted, tinted with a transparent color, tinted by an animation that ends with
// blue, and tinted and blurred. Then blurred, blurred and larger than its file, the
// default of a missing one, and one behind a yellow box.
function ImageEffects() {
  const progress = useAnimatedValue(0);
  useEffect(() => {
    Animated.timing(progress, {toValue: 1, duration: 100, useNativeDriver: true}).start();
  }, [progress]);
  const tintColor = progress.interpolate({
    inputRange: [0, 1],
    outputRange: ['#ff0000', '#0000ff'],
  });
  return (
    <View style={[styles.window, styles.grid]}>
      <Image source={FADED} tintColor="#1f6feb" style={styles.image} />
      <Image source={FADED} style={[styles.image, {tintColor: '#ff000080'}]} />
      <Animated.Image source={LARGE} style={[styles.image, {tintColor}]} />
      <Image source={FADED} tintColor="#1f6feb" blurRadius={4} style={styles.image} />
      <Image source={LARGE} blurRadius={4} style={styles.image} />
      <Image source={{uri: TINY}} blurRadius={8} style={styles.image} />
      <Image
        source={{uri: 'file:///missing.png'}}
        defaultSource={SMALL}
        resizeMode="contain"
        style={styles.image}
      />
      <ImageBackground source={LARGE} style={styles.image} imageStyle={{borderRadius: 20}}>
        <View style={[styles.tiny, {backgroundColor: '#ffff00'}]} />
      </ImageBackground>
    </View>
  );
}

const EVENTS = ['onLoadStart', 'onLoad', 'onError', 'onLoadEnd'];

// Green once all it expects has happened in this order, and red after anything
// else.
function Expect({events, children}) {
  const [happened, setHappened] = useState([]);
  const isRight = happened.every((event, index) => event === events[index]);
  const isDone = happened.length === events.length;
  const backgroundColor = !isRight ? '#ff0000' : isDone ? '#00ff00' : '#ffff00';
  const report = event => setHappened(before => [...before, event]);
  return <View style={[styles.square, {backgroundColor}]}>{children(report)}</View>;
}

function WatchedImage({report, source}) {
  const handlers = EVENTS.map(name => [
    name,
    ({nativeEvent}) => {
      const {source: loaded, error, responseCode = 'reason'} = nativeEvent ?? {};
      const size = loaded && ` ${loaded.width}x${loaded.height}`;
      const details = size ?? (error ? ` ${responseCode}` : '');
      report(name + details);
    },
  ]);
  return <Image source={source} style={styles.tiny} {...Object.fromEntries(handlers)} />;
}

function MeasuredImage({report, uri, headers}) {
  const latest = useRef(report);
  useEffect(() => {
    const onSize = (width, height) => latest.current(`${width}x${height}`);
    const onError = error =>
      latest.current(error.message.includes('missing') ? 'missing' : `${error}`);
    if (headers) {
      Image.getSizeWithHeaders(uri, headers, onSize, onError);
    } else {
      Image.getSize(uri, onSize, onError);
    }
  }, [uri, headers]);
  return null;
}

function ImageEvents() {
  const loaded = ['onLoadStart', 'onLoad 400x300', 'onLoadEnd'];
  const failed = ['onLoadStart', 'onError reason', 'onLoadEnd'];
  const broken = 'data:image/png;base64,aGk=';
  const {uri} = Image.resolveAssetSource(LARGE);
  return (
    <View style={styles.window}>
      <Expect events={loaded}>
        {report => <WatchedImage report={report} source={LARGE} />}
      </Expect>
      <Expect events={failed}>
        {report => <WatchedImage report={report} source={{uri: broken}} />}
      </Expect>
      <Expect events={['400x300']}>{report => <MeasuredImage report={report} uri={uri} />}</Expect>
      <Expect events={['missing']}>
        {report => <MeasuredImage report={report} uri="file:///missing.png" />}
      </Expect>
      <Expect events={['taken away']}>{report => <ShortImage report={report} />}</Expect>
    </View>
  );
}

function WebImage() {
  return <Image source={{uri: `${global.server}/image`}} style={{flex: 1}} />;
}

// Downloads images before it shows them.
function CachedImages() {
  const [isReady, setIsReady] = useState(false);
  const uri = path => global.server + path;
  const loaded = ['onLoadStart', 'onLoad 64x48', 'onLoadEnd'];
  const image = (events, path, cache, after) => (
    <Expect events={events}>
      {report => {
        const watch = event => {
          report(event);
          if (event === 'onLoadEnd') {
            after?.(report);
          }
        };
        return <WatchedImage report={watch} source={{uri: uri(path), cache}} />;
      }}
    </Expect>
  );
  const query = async (paths, report) => {
    const found = await Image.queryCache(paths.map(uri));
    report(paths.map(path => found[uri(path)] ?? 'nowhere').join());
  };
  const queryKept = report => query(['/kept', '/old'], report);
  return (
    <View style={styles.window}>
      <Expect events={['true,true,false,failed', 'disk,disk,nowhere']}>
        {report => <PrefetchedImages report={report} query={query} onDone={setIsReady} />}
      </Expect>
      {isReady && image([...loaded, 'disk/memory,disk'], '/kept', 'only-if-cached', queryKept)}
      {isReady && image(['onLoadStart', 'onError reason', 'onLoadEnd'], '/private', 'only-if-cached')}
      {isReady && image(loaded, '/private', 'reload')}
    </View>
  );
}

function PrefetchedImages({report, query, onDone}) {
  const latest = useRef(report);
  useEffect(() => {
    const prefetch = path => Image.prefetch(global.server + path).catch(() => 'failed');
    Promise.all(['/kept', '/old', '/private', '/missing'].map(prefetch))
      .then(results => latest.current(results.join()))
      .then(() => query(['/kept', '/old', '/private'], latest.current))
      .then(() => onDone(true));
  }, []);
  return null;
}

function WebImages() {
  const [isLoggedIn, setIsLoggedIn] = useState(false);
  useEffect(() => {
    fetch(`${global.server}/login`).then(() => setIsLoggedIn(true));
  }, []);
  const loaded = ['onLoadStart', 'onLoad 64x48', 'onLoadEnd'];
  const failed = reason => ['onLoadStart', `onError ${reason}`, 'onLoadEnd'];
  // To the app it's another server.
  const slow = `${global.server.replace('127.0.0.1', 'localhost')}/never`;
  const web = (events, path, headers) => (
    <Expect events={events}>
      {report => <WatchedImage report={report} source={{uri: global.server + path, headers}} />}
    </Expect>
  );
  return (
    <View style={styles.window}>
      <View style={styles.square}>
        {[...Array(8).keys()].map(index => (
          <Image key={index} source={{uri: `${slow}/${index}`}} style={styles.tiny} />
        ))}
      </View>
      <Expect events={['onLoadStart', 'onLoad 400x300', 'onLoadEnd']}>
        {report => <WatchedImage report={report} source={LARGE} />}
      </Expect>
      {isLoggedIn && web(loaded, '/private', {'X-Name': 'value'})}
      {isLoggedIn && web(loaded, '/moved')}
      {isLoggedIn && web(failed(404), '/missing')}
      {isLoggedIn && web(failed('reason'), '/broken')}
      {isLoggedIn && (
        <Expect events={[...failed(401), ...loaded]}>
          {report => <RenewedImage report={report} />}
        </Expect>
      )}
      <Expect events={['64x48']}>
        {report => <MeasuredImage report={report} uri={`${global.server}/picture`} />}
      </Expect>
      <Expect events={['64x48']}>
        {report => (
          <MeasuredImage report={report} uri={`${global.server}/token`} headers={NEW_TOKEN} />
        )}
      </Expect>
      <Expect events={['missing']}>
        {report => <MeasuredImage report={report} uri={`${global.server}/missing`} />}
      </Expect>
      <Expect events={['0.5 of 1000', '1 of 1000']}>
        {report => <ProgressingImage report={report} />}
      </Expect>
      <Expect events={['onLoadStart', 'onLoad 64x48', 'onLoadEnd', '64x48']}>
        {report => <BlobImage report={report} />}
      </Expect>
      <Image
        source={{uri: `${slow}/last`}}
        defaultSource={{uri: `${global.server}/picture`}}
        style={styles.square}
      />
    </View>
  );
}

// Shows and then measures an image that it downloaded itself.
function BlobImage({report}) {
  const [blob, setBlob] = useState(null);
  const [isLoaded, setIsLoaded] = useState(false);
  useEffect(() => {
    fetch(`${global.server}/picture`)
      .then(response => response.blob())
      .then(setBlob);
  }, []);
  if (!blob) {
    return null;
  }
  const uri = URL.createObjectURL(blob);
  const watch = event => {
    report(event);
    setIsLoaded(event === 'onLoadEnd');
  };
  return (
    <>
      <WatchedImage report={watch} source={{uri}} />
      {isLoaded && <MeasuredImage report={report} uri={uri} />}
    </>
  );
}

const NEW_TOKEN = {Authorization: 'new'};

function ProgressingImage({report}) {
  const onProgress = ({nativeEvent: {progress, loaded, total}}) =>
    report(loaded === progress * total ? `${progress} of ${total}` : 'wrong');
  const source = {uri: `${global.server}/halves`};
  return <Image source={source} onProgress={onProgress} style={styles.tiny} />;
}

// Gets a new token when the old one is refused.
function RenewedImage({report}) {
  const [token, setToken] = useState('old');
  const watch = event => {
    report(event);
    if (event === 'onError 401') {
      setToken('new');
    }
  };
  const source = {uri: `${global.server}/token`, headers: {Authorization: token}};
  return <WatchedImage report={watch} source={source} />;
}

// Goes as soon as it starts to load.
function ShortImage({report}) {
  const [isShown, setIsShown] = useState(true);
  const onLoadStart = () => {
    setIsShown(false);
    report('taken away');
  };
  // It's the only one of this size, so it isn't there already.
  return (
    isShown && <Image source={LARGE} style={styles.short} onLoadStart={onLoadStart} />
  );
}

const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#00000080',
  },
  window: {flex: 1, flexDirection: 'row', backgroundColor: '#ffffff'},
  grid: {flexWrap: 'wrap', alignContent: 'flex-start', gap: 20, padding: 20},
  texts: {width: 180, alignItems: 'flex-start', gap: 8},
  text: {fontSize: 16, color: '#000000', backgroundColor: '#ffff00'},
  // Text cuts what reaches out of its lines, unless it's told not to.
  heading: {fontSize: 22, color: '#000000', overflow: 'visible'},
  large: {fontSize: 22, color: '#ff0000'},
  cell: {width: 80, height: 80, backgroundColor: '#ffff00'},
  square: {width: 50, height: 50},
  badge: {paddingHorizontal: 8, borderRadius: 10},
  tiny: {width: 10, height: 10},
  short: {width: 30, height: 5},
  image: {width: 80, height: 80, backgroundColor: '#dddddd'},
  framed: {borderWidth: 6, borderColor: '#404040', borderRadius: 20, padding: 4},
  // A trick that only works if transparent borders are.
  triangle: {
    borderLeftWidth: 40,
    borderRightWidth: 40,
    borderBottomWidth: 80,
    borderColor: 'transparent',
    borderBottomColor: '#0000ff',
  },
  scrollView: {width: 200, height: 200, flexGrow: 0, backgroundColor: '#dddddd'},
  list: {width: 100, height: 200, flexGrow: 0, backgroundColor: '#dddddd'},
  rows: {width: 100, flexGrow: 0},
  blended: {
    width: 60,
    height: 60,
    left: 30,
    backgroundImage: 'linear-gradient(to right, #204080, white)',
  },
  filtered: {
    width: 70,
    height: 60,
    backgroundImage: 'linear-gradient(to right, #40a060, #ffff00)',
  },
  corner: {width: 30, height: 30, backgroundColor: '#ff0000'},
  overflowing: {top: 20, left: 20, width: 80, height: 80, backgroundColor: '#ff0000'},
  pair: {width: 200, height: 200},
  box: {position: 'absolute', width: 100, height: 100},
  red: {left: 20, top: 20, backgroundColor: '#ff0000'},
  blue: {left: 60, top: 60, backgroundColor: '#0000ff'},
});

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

// Text and a field with blue behind them, then whether the user wants less motion and more
// contrast.
function UserNeeds() {
  const [needs, setNeeds] = useState([false, false]);
  useEffect(() => {
    const update = () =>
      Promise.all([
        AccessibilityInfo.isReduceMotionEnabled(),
        AccessibilityInfo.isDarkerSystemColorsEnabled(),
      ]).then(setNeeds);
    update();
    AccessibilityInfo.addEventListener('reduceMotionChanged', update);
    AccessibilityInfo.addEventListener('darkerSystemColorsChanged', update);
  }, []);
  const text = {width: 50, padding: 0, lineHeight: 20, color: '#0000ff', backgroundColor: '#0000ff'};
  return (
    <View style={{flexDirection: 'row', alignItems: 'flex-start'}}>
      <Text style={text}>a</Text>
      <TextInput autoFocus multiline caretHidden style={text} />
      {needs.map((isOn, index) => (
        <View
          key={index}
          style={{width: 50, height: 50, backgroundColor: isOn ? '#00ff00' : '#ff0000'}}
        />
      ))}
    </View>
  );
}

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

// The text says when the first field loses the focus. The second has no menu.
function MenuFields() {
  const [heard, setHeard] = useState('');
  const style = {height: 40, padding: 0, fontSize: 20, color: '#808080'};
  return (
    <>
      <TextInput
        autoFocus
        caretHidden
        aria-label="First"
        defaultValue="one two"
        onBlur={() => setHeard('blur')}
        style={style}
      />
      <TextInput aria-label="Without" contextMenuHidden style={style} />
      <Text>{heard}</Text>
    </>
  );
}

// Shows things on a light and on a dark background.
function OnBoth({children}) {
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      {['#ffffff', '#202020'].map(backgroundColor => (
        <View key={backgroundColor} style={{flex: 1, padding: 10, gap: 10, backgroundColor}}>
          {children}
        </View>
      ))}
    </View>
  );
}

function Switches() {
  const colors = {trackColor: {false: '#ffaa00', true: '#00aa00'}, thumbColor: '#ffff00'};
  return (
    <OnBoth>
      {[{}, {disabled: true}, colors].map((props, index) => (
        <View key={index} style={{flexDirection: 'row', gap: 10}}>
          <Switch {...props} />
          <Switch {...props} value />
        </View>
      ))}
    </OnBoth>
  );
}

// The second switch stays as it is, and the third is disabled.
function UsedSwitches() {
  const [isOn, setIsOn] = useState(false);
  const [heard, setHeard] = useState([]);
  const hear = what => setHeard(heard => [...heard, what]);
  return (
    <View>
      <Switch
        aria-label="Sound"
        value={isOn}
        onValueChange={setIsOn}
        onChange={({nativeEvent}) => hear(nativeEvent.value)}
      />
      <Switch aria-label="Stuck" value onValueChange={hear} />
      <Switch aria-label="Disabled" disabled onValueChange={hear} />
      <Text>{heard.join(' ')}</Text>
    </View>
  );
}

function StoppedIndicators() {
  return (
    <OnBoth>
      {[{}, {size: 'large'}, {size: 60, color: '#ff0000'}].map((props, index) => (
        <ActivityIndicator key={index} animating={false} hidesWhenStopped={false} {...props} />
      ))}
    </OnBoth>
  );
}

// Each click on the window moves on to the next.
function Indicator() {
  const [index, setIndex] = useState(0);
  const states = [{}, {animating: false, hidesWhenStopped: false}, {animating: false}];
  return (
    <Pressable onPress={() => setIndex(index + 1)} style={{flex: 1}}>
      {index < 3 ? (
        <ActivityIndicator aria-label="Loading" size={60} color="#ff0000" {...states[index]} />
      ) : (
        <Text>Done</Text>
      )}
    </Pressable>
  );
}

// An indicator that's out of view until it's scrolled to. The bar turns green once an
// animation has ended that was never seen.
function IndicatorBelow() {
  const [hasEnded, setHasEnded] = useState(false);
  const x = useAnimatedValue(0);
  useEffect(() => {
    const config = {toValue: 100, duration: 1000, useNativeDriver: true};
    Animated.timing(x, config).start(() => setHasEnded(true));
  }, [x]);
  return (
    <ScrollView>
      <View style={{height: 100, backgroundColor: hasEnded ? '#00ff00' : '#0000ff'}} />
      <Animated.View style={{height: 100, marginTop: 200, transform: [{translateX: x}]}} />
      <ActivityIndicator size={60} color="#ff0000" />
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

AppRegistry.registerComponent('Alerts', () => Alerts);
AppRegistry.registerComponent('MenuFields', () => MenuFields);
AppRegistry.registerComponent('DarkMenuFields', () => () => {
  useState(() => Appearance.setColorScheme('dark'));
  return (
    <View style={{flex: 1, backgroundColor: '#202020'}}>
      <MenuFields />
    </View>
  );
});
AppRegistry.registerComponent('Switches', () => Switches);
AppRegistry.registerComponent('UsedSwitches', () => UsedSwitches);
AppRegistry.registerComponent('StoppedIndicators', () => StoppedIndicators);
AppRegistry.registerComponent('IndicatorBelow', () => IndicatorBelow);
AppRegistry.registerComponent('Indicator', () => Indicator);
AppRegistry.registerComponent('Modals', () => Modals);
AppRegistry.registerComponent('FadingModal', () => () => <MovingModal animationType="fade" />);
AppRegistry.registerComponent('SlidingModal', () => () => <MovingModal animationType="slide" />);
AppRegistry.registerComponent('FlashingModal', () => FlashingModal);
AppRegistry.registerComponent('ToldModal', () => ToldModal);
AppRegistry.registerComponent('Announcing', () => Announcing);
AppRegistry.registerComponent('UserNeeds', () => UserNeeds);
AppRegistry.registerComponent('AppFonts', () => AppFonts);
AppRegistry.registerComponent('Borders', () => Borders);
AppRegistry.registerComponent('Clipping', () => Clipping);
AppRegistry.registerComponent('ClippedButton', () => ClippedButton);
AppRegistry.registerComponent('Cursors', () => Cursors);
AppRegistry.registerComponent('CutText', () => CutText);
AppRegistry.registerComponent('TextLayouts', () => TextLayouts);
AppRegistry.registerComponent('TextLines', () => TextLines);
AppRegistry.registerComponent('ViewsInText', () => ViewsInText);
AppRegistry.registerComponent('TextStyles', () => TextStyles);
AppRegistry.registerComponent('ColorScheme', () => ColorScheme);
AppRegistry.registerComponent('Outlines', () => Outlines);
AppRegistry.registerComponent('Shadows', () => Shadows);
AppRegistry.registerComponent('Gradients', () => Gradients);
AppRegistry.registerComponent('Fetching', () => Fetching);
AppRegistry.registerComponent('Focus', () => Focus);
AppRegistry.registerComponent('LinkInText', () => LinkInText);
AppRegistry.registerComponent('Links', () => Links);
AppRegistry.registerComponent('Filters', () => Filters);
AppRegistry.registerComponent('Blending', () => Blending);
AppRegistry.registerComponent('Stacking', () => Stacking);
AppRegistry.registerComponent('Scrolling', () => Scrolling);
AppRegistry.registerComponent('History', () => History);
AppRegistry.registerComponent('FocusedButtons', () => FocusedButtons);
AppRegistry.registerComponent('HoveredButtons', () => HoveredButtons);
AppRegistry.registerComponent('Images', () => Images);
AppRegistry.registerComponent('ImageEffects', () => ImageEffects);
AppRegistry.registerComponent('ImageEvents', () => ImageEvents);
AppRegistry.registerComponent('WebImage', () => WebImage);
AppRegistry.registerComponent('WebImages', () => WebImages);
AppRegistry.registerComponent('CachedImages', () => CachedImages);
AppRegistry.registerComponent('Lists', () => Lists);
AppRegistry.registerComponent('LongList', () => LongList);
AppRegistry.registerComponent('Messages', () => Messages);
AppRegistry.registerComponent('MovingButton', () => MovingButton);
AppRegistry.registerComponent('Animations', () => Animations);
AppRegistry.registerComponent('PinnedBar', () => PinnedBar);
AppRegistry.registerComponent('Sections', () => Sections);
AppRegistry.registerComponent('InvertedSections', () => () => <Sections inverted />);
AppRegistry.registerComponent('Waiting', () => Waiting);
AppRegistry.registerComponent('Transforms', () => Transforms);
AppRegistry.registerComponent('Shortcuts', () => Shortcuts);
AppRegistry.registerComponent('TurnedButton', () => TurnedButton);
AppRegistry.registerComponent('ChangedFields', () => ChangedFields);
AppRegistry.registerComponent('FieldEvents', () => FieldEvents);
AppRegistry.registerComponent('GrowingField', () => GrowingField);
AppRegistry.registerComponent('ControlledField', () => ControlledField);
AppRegistry.registerComponent('FieldWithShortcuts', () => FieldWithShortcuts);
AppRegistry.registerComponent('TextInputs', () => TextInputs);
AppRegistry.registerComponent('SubmittingField', () => () => <GrowingField submits />);
AppRegistry.registerComponent('SelectableText', () => SelectableText);
AppRegistry.registerComponent('Mentions', () => Mentions);
AppRegistry.registerComponent('CopiedFields', () => CopiedFields);
AppRegistry.registerComponent('ReplacedWord', () => () => <EditedField wants="aa a aa" />);
AppRegistry.registerComponent('ReplacedLine', () => () => <EditedField wants="a" />);
AppRegistry.registerComponent('SelectedField', () => () => <EditedField wants="a" selectTextOnFocus />);
AppRegistry.registerComponent('PasswordField', () => () => <EditedField wants="aa bb aaa" secureTextEntry />);
AppRegistry.registerComponent('Accessible', () => Accessible);
AppRegistry.registerComponent('AccessibleDialog', () => AccessibleDialog);
AppRegistry.registerComponent('Assisted', () => Assisted);
AppRegistry.registerComponent('AssistedText', () => AssistedText);
