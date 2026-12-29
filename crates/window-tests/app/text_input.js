import {useRef, useState} from 'react';
import {AppRegistry, Text, TextInput, View} from 'react-native';
import {useShortcut} from 'thinpane';

// The colors of these fields' checks are green while the text is the expected one.
export function Field({wants, change = text => text, style, ...props}) {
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

// The arrows go through a menu, whose picked row is green, and Enter closes it. The bar is as
// long as the text up to the "b", and red once it was submitted.
function FieldWithMenu() {
  const [text, setText] = useState('');
  const [picked, setPicked] = useState(0);
  const [isOpen, setIsOpen] = useState(true);
  const [isSubmitted, setIsSubmitted] = useState(false);
  useShortcut('ArrowDown', isOpen ? () => setPicked(old => Math.min(old + 1, 3)) : null, {
    whileTyping: true,
    repeats: true,
  });
  useShortcut('Enter', isOpen ? () => setIsOpen(false) : null, {whileTyping: true});
  return (
    <>
      <TextInput
        autoFocus
        onChangeText={setText}
        onSubmitEditing={() => setIsSubmitted(true)}
        style={{height: 50, padding: 0, fontSize: 30}}
      />
      <View
        style={{
          width: 20 * (text.indexOf('b') + 1),
          height: 50,
          backgroundColor: isSubmitted ? '#ff0000' : '#0000ff',
        }}
      />
      {isOpen &&
        [0, 1, 2, 3].map(row => (
          <View
            key={row}
            style={{height: 25, backgroundColor: row === picked ? '#00ff00' : '#ffff00'}}
          />
        ))}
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

AppRegistry.registerComponent('ChangedFields', () => ChangedFields);
AppRegistry.registerComponent('FieldEvents', () => FieldEvents);
AppRegistry.registerComponent('GrowingField', () => GrowingField);
AppRegistry.registerComponent('ControlledField', () => ControlledField);
AppRegistry.registerComponent('FieldWithMenu', () => FieldWithMenu);
AppRegistry.registerComponent('FieldWithShortcuts', () => FieldWithShortcuts);
AppRegistry.registerComponent('TextInputs', () => TextInputs);
AppRegistry.registerComponent('SubmittingField', () => () => <GrowingField submits />);
AppRegistry.registerComponent('Mentions', () => Mentions);
AppRegistry.registerComponent('ReplacedWord', () => () => <EditedField wants="aa a aa" />);
AppRegistry.registerComponent('ReplacedLine', () => () => <EditedField wants="a" />);
AppRegistry.registerComponent('SelectedField', () => () => <EditedField wants="a" selectTextOnFocus />);
AppRegistry.registerComponent('PasswordField', () => () => <EditedField wants="aa bb aaa" secureTextEntry />);
