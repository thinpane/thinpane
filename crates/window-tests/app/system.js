import {useEffect, useState} from 'react';
import {
  AccessibilityInfo,
  Appearance,
  AppRegistry,
  AppState,
  BackHandler,
  Dimensions,
  Linking,
  PlatformColor,
  Pressable,
  Text,
  TextInput,
  TurboModuleRegistry,
  useColorScheme,
  View,
} from 'react-native';
import {system, useCloseRequest, useWindow, useWindowTitle} from 'thinpane';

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

// A green square, and nothing on the rest of the window. A click chooses light mode.
function Background() {
  return (
    <Pressable onPress={() => Appearance.setColorScheme('light')} style={{flex: 1}}>
      <View style={{width: 20, height: 20, backgroundColor: '#00ff00'}} />
    </Pressable>
  );
}

// A box with the accent color on the left, and on the right a text whose lines and background
// have it, then a border and a field. The other half has what's readable on it, and a
// fallback for a color that no desktop has.
function AccentColors() {
  const accent = PlatformColor('systemBlue', 'AccentColor');
  const text = {width: 100, height: 40, fontSize: 30, lineHeight: 40, color: accent};
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <View style={{flexDirection: 'row'}}>
        <View style={{width: 100, height: 40, backgroundColor: accent}} />
        <Text style={text}>████</Text>
      </View>
      <View style={{height: 40, borderWidth: 20, borderColor: accent}} />
      <TextInput defaultValue="████" style={[text, {padding: 0}]} />
      <View style={{height: 40, backgroundColor: PlatformColor('AccentColorText')}} />
      <View
        style={{height: 40, backgroundColor: PlatformColor('systemBlue', {fallback: '#00ff00'})}}
      />
    </View>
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

// The left half counts in the title, which stops at 2. The right one opens and closes a
// dialog that has its own.
function Titles() {
  const [count, setCount] = useState(0);
  const [isOpen, setIsOpen] = useState(false);
  useWindowTitle(count < 2 ? `Chats (${count})` : null);
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      <Pressable onPress={() => setCount(count + 1)} style={{flex: 1, backgroundColor: '#ff0000'}} />
      <Pressable onPress={() => setIsOpen(!isOpen)} style={{flex: 1, backgroundColor: '#0000ff'}}>
        {isOpen && <TitledDialog />}
      </Pressable>
    </View>
  );
}

function TitledDialog() {
  useWindowTitle('Settings');
  return <View style={{height: 50, backgroundColor: '#ffff00'}} />;
}

// Blue once there's something to save, which a press on the left does, and gets wider
// each time the window should close. A press on the right quits without asking.
function Unsaved() {
  const [hasChanges, setHasChanges] = useState(false);
  const [asked, setAsked] = useState(0);
  useCloseRequest(hasChanges ? () => setAsked(asked + 1) : null);
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      <Pressable
        onPress={() => setHasChanges(!hasChanges)}
        style={{width: 50 + asked * 50, backgroundColor: hasChanges ? '#0000ff' : '#ff0000'}}
      />
      <Pressable
        onPress={() => BackHandler.exitApp()}
        style={{flex: 1, backgroundColor: '#ffff00'}}
      />
    </View>
  );
}

// A press changes how the window is shown. From the left: maximized and full screen, which
// are blue when they are, minimized, and closed.
function WindowButtons() {
  const {isMaximized, isFullScreen, close, minimize, setMaximized, setFullScreen} = useWindow();
  // Only for the user.
  useCloseRequest(() => {});
  const buttons = [
    [isMaximized ? '#0000ff' : '#ff0000', () => setMaximized(!isMaximized)],
    [isFullScreen ? '#0000ff' : '#ff0000', () => setFullScreen(!isFullScreen)],
    ['#ffff00', minimize],
    ['#00ff00', close],
  ];
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      {buttons.map(([backgroundColor, onPress], index) => (
        <Pressable key={index} onPress={onPress} style={{width: 50, backgroundColor}} />
      ))}
    </View>
  );
}

// A tenth as large as the screen, on yellow as large as the window.
function ScreenSize() {
  const [{window, screen}, setDimensions] = useState({
    window: Dimensions.get('window'),
    screen: Dimensions.get('screen'),
  });
  useEffect(() => {
    Dimensions.addEventListener('change', setDimensions);
  }, []);
  const box = {width: screen.width / 10, height: screen.height / 10, backgroundColor: '#0000ff'};
  return (
    <View style={{width: window.width, height: window.height, backgroundColor: '#ffff00'}}>
      <View style={box} />
    </View>
  );
}

// Gets stuck when pressed.
function Stuck({asks}) {
  const loop = () => {
    while (true);
  };
  useCloseRequest(asks ? () => {} : null);
  return <Pressable onPress={loop} style={{flex: 1, backgroundColor: '#ff0000'}} />;
}

// Says when it has saved, which takes a second and starts once it's closed.
function SavesWhenClosed() {
  useEffect(() => {
    AppState.addEventListener('change', async state => {
      console.log(state);
      const end = Date.now() + 1000;
      while (Date.now() < end);
      await new Promise(resolve => setTimeout(resolve, 0));
      console.log('saved');
    });
  }, []);
  return <View style={{flex: 1, backgroundColor: '#ff0000'}} />;
}

// Turns green if the app's own native module answers a press.
function CallsModule() {
  const [color, setColor] = useState('#0000ff');
  const call = async () => {
    const Greetings = TurboModuleRegistry.getEnforcing('Greetings');
    const said = [Greetings.hello('you'), await Greetings.goodbye('you')];
    setColor(said.join() === 'Hello, you,Goodbye, you' ? '#00ff00' : '#ff0000');
  };
  return <Pressable onPress={call} style={{flex: 1, backgroundColor: color}} />;
}

// Its title is the system it runs on, and what modules of the app say whose names are like ours.
function KnowsSystem() {
  const modules = ['System', 'Window'].map(name => TurboModuleRegistry.getEnforcing(name));
  useWindowTitle([system, ...modules.map(module => module.name())].join(', '));
  return null;
}

AppRegistry.registerComponent('KnowsSystem', () => KnowsSystem);
AppRegistry.registerComponent('CallsModule', () => CallsModule);
AppRegistry.registerComponent('AccentColors', () => AccentColors);
AppRegistry.registerComponent('UserNeeds', () => UserNeeds);
AppRegistry.registerComponent('Background', () => Background);
AppRegistry.registerComponent('ColorScheme', () => ColorScheme);
AppRegistry.registerComponent('Focus', () => Focus);
AppRegistry.registerComponent('ScreenSize', () => ScreenSize);
AppRegistry.registerComponent('Links', () => Links);
AppRegistry.registerComponent('Titles', () => Titles);
AppRegistry.registerComponent('Unsaved', () => Unsaved);
AppRegistry.registerComponent('WindowButtons', () => WindowButtons);
AppRegistry.registerComponent('Stuck', () => () => <Stuck asks />);
AppRegistry.registerComponent('SavesWhenClosed', () => SavesWhenClosed);
AppRegistry.registerComponent('StuckForever', () => Stuck);
