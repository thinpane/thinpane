import {useState} from 'react';
import {AppRegistry, Pressable, StyleSheet, Text, View} from 'react-native';

function Button({label, onPress}) {
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={({pressed}) => [styles.button, pressed && styles.pressed]}>
      <Text style={styles.label}>{label}</Text>
    </Pressable>
  );
}

function Counter() {
  const [count, setCount] = useState(0);
  return (
    <View style={styles.window}>
      <Text style={styles.count}>{count}</Text>
      <Text style={styles.hint}>
        Pressed <Text style={styles.strong}>{count}</Text>{' '}
        {count === 1 ? 'time' : 'times'} 👋
      </Text>
      <View style={styles.row}>
        <Button label="Add one" onPress={() => setCount(count => count + 1)} />
        <Button label="Reset" onPress={() => setCount(0)} />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  window: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 16,
    backgroundColor: '#f6f8fa',
  },
  count: {fontSize: 96, fontWeight: '700', color: '#1f2328'},
  hint: {fontSize: 16, color: '#59636e'},
  strong: {fontWeight: '700', color: '#1f2328'},
  row: {flexDirection: 'row', gap: 12, marginTop: 16},
  button: {
    paddingHorizontal: 20,
    paddingVertical: 10,
    borderRadius: 8,
    backgroundColor: '#1f6feb',
  },
  pressed: {backgroundColor: '#0b3d91'},
  label: {fontSize: 16, fontWeight: '600', color: 'white'},
});

AppRegistry.registerComponent('Counter', () => Counter);
