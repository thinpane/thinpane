import {useState} from 'react';
import {AppRegistry, Pressable, Text, TextInput, View} from 'react-native';
import {useWindow, Window, WindowDragArea} from 'thinpane';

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

function OtherWindow() {
  return (
    <Window width={200} height={100} titleBar="custom">
      <TitleBar />
    </Window>
  );
}

// The test app gives the main window of those that start with `TitleBar` a custom one.
AppRegistry.registerComponent('TitleBar', () => TitleBar);
AppRegistry.registerComponent('TitleBarSearch', () => Search);
AppRegistry.registerComponent('Other window with TitleBar', () => OtherWindow);
