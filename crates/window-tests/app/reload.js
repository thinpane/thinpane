// An app with several windows that runs in development mode.

import {useState} from 'react';
import {AppRegistry, DevSettings, Pressable} from 'react-native';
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

AppRegistry.registerComponent('ReloadingWindow', () => ReloadingWindow);
