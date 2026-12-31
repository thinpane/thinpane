import {useState} from 'react';
import {AppRegistry, Button, Text, View} from 'react-native';
import * as Clipboard from '@thinpane/clipboard';

const HTML = {preferredFormat: Clipboard.StringFormat.HTML};

const ACTIONS = {
  Has: () => Clipboard.hasStringAsync(),
  Get: () => Clipboard.getStringAsync(),
  'Get HTML': () => Clipboard.getStringAsync(HTML),
  Set: () => {
    // The last one stays.
    Clipboard.setStringAsync('old');
    return Clipboard.setStringAsync('é👋');
  },
  'Set HTML': () =>
    Clipboard.setStringAsync('<p>é <b>a</b></p>', {inputFormat: Clipboard.StringFormat.HTML}),
  'Set and get': () => {
    Clipboard.setStringAsync('now');
    return Clipboard.getStringAsync();
  },
};

function Copying() {
  const [results, setResults] = useState([]);
  const run = async name => {
    let result;
    try {
      result = JSON.stringify(await ACTIONS[name]());
    } catch (error) {
      result = `${error.code} ${error.message}`;
    }
    setResults(old => [...old, `${name}: ${result}`]);
  };
  return (
    <View>
      {Object.keys(ACTIONS).map(name => (
        <Button key={name} title={name} onPress={() => run(name)} />
      ))}
      {results.map((result, index) => (
        <Text key={index}>{`${index + 1}. ${result}`}</Text>
      ))}
    </View>
  );
}

AppRegistry.registerComponent('Copying', () => Copying);
