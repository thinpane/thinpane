import {useState} from 'react';
import {AppRegistry, Button, Text, View} from 'react-native';
import * as SecureStore from '@thinpane/secure-store';

// Longer than what some systems can have in one entry.
const LONG = 'aé€😀'.repeat(1000);

const ACTIONS = {
  Available: async () => String(await SecureStore.isAvailableAsync()),
  Get: async () => String(await SecureStore.getItemAsync('some.key')),
  Set: async () => {
    // The last one stays.
    SecureStore.setItemAsync('some.key', 'old');
    await SecureStore.setItemAsync('some.key', 'new');
    return 'done';
  },
  Delete: async () => {
    await SecureStore.deleteItemAsync('some.key');
    return 'done';
  },
  Long: async () => {
    await SecureStore.setItemAsync('long', LONG);
    return String((await SecureStore.getItemAsync('long')) === LONG);
  },
  Empty: async () => {
    await SecureStore.setItemAsync('empty', '');
    return JSON.stringify(await SecureStore.getItemAsync('empty'));
  },
  'Bad key': () => SecureStore.getItemAsync('some key'),
  'Bad value': () => SecureStore.setItemAsync('some.key', 1),
};

function Secrets() {
  const [results, setResults] = useState([]);
  const [count, setCount] = useState(0);
  const run = async name => {
    let result;
    try {
      result = await ACTIONS[name]();
    } catch (error) {
      result = error.code ?? error.message.split('.')[0];
    }
    setResults(old => [...old, `${name}: ${result}`]);
  };
  return (
    <View>
      {Object.keys(ACTIONS).map(name => (
        <Button key={name} title={name} onPress={() => run(name)} />
      ))}
      <Button title={`Count ${count}`} onPress={() => setCount(count + 1)} />
      {results.map((result, index) => (
        <Text key={index}>{`${index + 1}. ${result}`}</Text>
      ))}
    </View>
  );
}

AppRegistry.registerComponent('Secrets', () => Secrets);
