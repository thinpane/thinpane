import {useState} from 'react';
import {Appearance, AppRegistry, Pressable, Text, TextInput, View} from 'react-native';
import {useShortcut, useWindow, Window, WindowDragArea} from 'thinpane';

// Has a button on the left, which counts presses in green, and text that can be selected on
// the right. What's below is blue while the window is maximized.
function TitleBar() {
  const {isMaximized, titleBarInsets} = useWindow();
  const [count, setCount] = useState(0);
  return (
    <View style={{flex: 1, backgroundColor: isMaximized ? '#0000ff' : '#ff0000'}}>
      <WindowDragArea
        style={{
          height: 40,
          paddingLeft: titleBarInsets.left,
          flexDirection: 'row',
          justifyContent: 'space-between',
          backgroundColor: '#ffff00',
        }}>
        <Pressable
          onPress={() => setCount(last => last + 1)}
          style={{width: 50, backgroundColor: `rgb(0, ${count * 50}, 0)`}}
        />
        <Text selectable style={{width: 50, backgroundColor: '#ffffff'}}>
          Text
        </Text>
      </WindowDragArea>
    </View>
  );
}

// A field in the title bar.
function Search() {
  return (
    <WindowDragArea style={{height: 40, backgroundColor: '#ffff00'}}>
      <TextInput style={{width: 80, height: 40, padding: 0, backgroundColor: '#ffffff'}} />
    </WindowDragArea>
  );
}

const BUTTON_COLORS = {minimize: '#00ff00', maximize: '#0000ff', close: '#ff0000'};

// Shows the desktop's buttons as squares on both sides.
function Buttons() {
  const {titleBarButtons} = useWindow();
  const show = names =>
    names.map(name => (
      <View key={name} style={{width: 20, height: 20, backgroundColor: BUTTON_COLORS[name]}} />
    ));
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <WindowDragArea style={{height: 40, flexDirection: 'row', backgroundColor: '#ffff00'}}>
        {show(titleBarButtons.left)}
        <View style={{flex: 1}} />
        {show(titleBarButtons.right)}
      </WindowDragArea>
    </View>
  );
}

function OtherWindow({children}) {
  return (
    <Window width={200} height={100} titleBar="custom">
      {children}
    </Window>
  );
}

// Starts at the top and reaches out of the window there. Has a button which counts presses in
// green. It's blue while the window is maximized.
function Plain() {
  const {isMaximized, isFullScreen, setFullScreen} = useWindow();
  const [count, setCount] = useState(0);
  useShortcut('F11', () => setFullScreen(!isFullScreen));
  return (
    <View style={{flex: 1, backgroundColor: isMaximized ? '#0000ff' : '#ff0000'}}>
      <Pressable
        onPress={() => setCount(last => last + 1)}
        style={{
          width: 50,
          height: 60,
          marginTop: -20,
          backgroundColor: `rgb(0, ${count * 50}, 0)`,
        }}
      />
    </View>
  );
}

function DarkPlain() {
  useState(() => Appearance.setColorScheme('dark'));
  return <Plain />;
}

// The test app gives the main window of those that start with `TitleBar` a custom one.
AppRegistry.registerComponent('TitleBar', () => TitleBar);
AppRegistry.registerComponent('TitleBarSearch', () => Search);
AppRegistry.registerComponent('Plain window', () => Plain);
AppRegistry.registerComponent('Dark window', () => DarkPlain);
AppRegistry.registerComponent('TitleBarButtons', () => Buttons);
AppRegistry.registerComponent('Other window with TitleBar', () => () => (
  <OtherWindow>
    <TitleBar />
  </OtherWindow>
));
AppRegistry.registerComponent('Other window with TitleBarButtons', () => () => (
  <OtherWindow>
    <Buttons />
  </OtherWindow>
));
