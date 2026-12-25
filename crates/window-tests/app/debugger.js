// What a debugger can stop and look into.

import {useState} from 'react';
import {AppRegistry, NativeModules, Pressable} from 'react-native';

// The test finds Metro with it.
console.log(`Script: ${NativeModules.SourceCode.getConstants().scriptURL}`);
console.log('An object', {answer: 42});

function Debugger() {
  const [color, setColor] = useState('#0000ff');
  const press = () => {
    const next = '#00ff00';
    debugger;
    setColor(next);
  };
  return <Pressable onPress={press} style={{flex: 1, backgroundColor: color}} />;
}

AppRegistry.registerComponent('Debugger', () => Debugger);
