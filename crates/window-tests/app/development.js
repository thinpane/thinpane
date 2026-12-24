// The app that runs in development mode.

import {useState} from 'react';
import {AppRegistry, DevSettings, Pressable, View} from 'react-native';

function fail() {
  throw new Error('Something is wrong');
}

function Broken() {
  return missing;
}

// Three blue buttons side by side, that turn green. The second fails too, and breaks the
// app the next time. The third reloads the app.
function Development() {
  const [colors, setColors] = useState(['#0000ff', '#0000ff', '#0000ff']);
  const [isBroken, setBroken] = useState(false);
  const failOrBreak = () => (colors[1] === '#00ff00' ? setBroken(true) : fail());
  const actions = [() => {}, failOrBreak, () => DevSettings.reload()];
  const press = pressed => {
    setColors(old => old.map((other, index) => (index === pressed ? '#00ff00' : other)));
    actions[pressed]();
  };
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      {colors.map((backgroundColor, index) => (
        <Pressable key={index} onPress={() => press(index)} style={{flex: 1, backgroundColor}} />
      ))}
      {isBroken && <Broken />}
    </View>
  );
}

AppRegistry.registerComponent('Development', () => Development);
