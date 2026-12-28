import {useState} from 'react';
import {AppRegistry, Pressable, StyleSheet, Text, View} from 'react-native';
import {useShortcut} from 'thinpane';

function Counter() {
  const [count, setCount] = useState(0);
  useShortcut('Mod+R', () => setCount(0));

  return (
    <View style={styles.window}>
      <Text style={styles.count}>{count}</Text>
      <Pressable style={styles.button} onPress={() => setCount(count + 1)}>
        <Text style={styles.label}>Add one</Text>
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  window: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 24,
    backgroundColor: '#16181c',
  },
  count: {fontSize: 128, fontWeight: '700', color: '#f4f5f6'},
  button: {
    paddingHorizontal: 24,
    paddingVertical: 12,
    borderRadius: 10,
    backgroundColor: '#f283b4',
  },
  label: {fontSize: 17, fontWeight: '600', color: '#0e0f12'},
});

AppRegistry.registerComponent('Counter', () => Counter);
