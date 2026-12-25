import {useEffect, useState} from 'react';
import {
  AccessibilityInfo,
  Appearance,
  AppRegistry,
  AppState,
  Linking,
  Pressable,
  Text,
  TextInput,
  useColorScheme,
  View,
} from 'react-native';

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

AppRegistry.registerComponent('UserNeeds', () => UserNeeds);
AppRegistry.registerComponent('ColorScheme', () => ColorScheme);
AppRegistry.registerComponent('Focus', () => Focus);
AppRegistry.registerComponent('Links', () => Links);
