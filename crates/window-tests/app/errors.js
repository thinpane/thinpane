// An app with everything that shows in the window in development mode.

import {useState} from 'react';
import {AppRegistry, Pressable, View} from 'react-native';

function Broken() {
  return missing;
}

// Four blue buttons side by side. The first two print something, the third fails and the
// last breaks the app.
function Errors() {
  const [isBroken, setBroken] = useState(false);
  const actions = [
    () => console.warn('This is a warning'),
    () => console.error('This is an error'),
    () => {
      throw new Error('Something is wrong');
    },
    () => setBroken(true),
  ];
  return (
    <View style={{flex: 1, flexDirection: 'row', gap: 10}}>
      {actions.map((action, index) => (
        <Pressable
          key={index}
          onPress={action}
          style={{flex: 1, height: 100, backgroundColor: '#0000ff'}}
        />
      ))}
      {isBroken && <Broken />}
    </View>
  );
}

AppRegistry.registerComponent('Errors', () => Errors);
