import {useState} from 'react';
import {Appearance, AppRegistry, Clipboard, Pressable, Text, TextInput, View} from 'react-native';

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

AppRegistry.registerComponent('MenuFields', () => MenuFields);
AppRegistry.registerComponent('DarkMenuFields', () => () => {
  useState(() => Appearance.setColorScheme('dark'));
  return (
    <View style={{flex: 1, backgroundColor: '#202020'}}>
      <MenuFields />
    </View>
  );
});
AppRegistry.registerComponent('CopiedFields', () => CopiedFields);
