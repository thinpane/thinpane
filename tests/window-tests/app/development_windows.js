// Apps with several windows that run in development mode.

import {useState} from 'react';
import {AppRegistry, DevSettings, Pressable, View} from 'react-native';
import {Window} from 'thinpane';

// A press opens another window, where one reloads the app.
function ReloadingWindow() {
  const [isOpen, setOpen] = useState(false);
  return (
    <Pressable
      onPress={() => setOpen(true)}
      style={{flex: 1, backgroundColor: isOpen ? '#00ff00' : '#0000ff'}}>
      {isOpen && (
        <Window width={200} height={100}>
          <Pressable
            onPress={() => DevSettings.reload()}
            style={{flex: 1, backgroundColor: '#ff0000'}}
          />
        </Window>
      )}
    </Pressable>
  );
}

// The other window has two buttons. The left one prints an error, and the right one fails.
function FailingWindow() {
  const fail = () => {
    throw new Error('Something is wrong');
  };
  return (
    <View style={{flex: 1, backgroundColor: '#0000ff'}}>
      <Window width={400} height={300}>
        <View style={{flex: 1, flexDirection: 'row'}}>
          <Pressable
            onPress={() => console.error('This is an error')}
            style={{flex: 1, backgroundColor: '#00ff00'}}
          />
          <Pressable onPress={fail} style={{flex: 1, backgroundColor: '#ff0000'}} />
        </View>
      </Window>
    </View>
  );
}

AppRegistry.registerComponent('ReloadingWindow', () => ReloadingWindow);
AppRegistry.registerComponent('FailingWindow', () => FailingWindow);
