import {useState} from 'react';
import {Button, StyleSheet, Text, View} from 'react-native';

export default function App() {
  const [count, setCount] = useState(0);
  return (
    <View style={styles.window}>
      <Text style={styles.title}>Hello from React Native</Text>
      <Text style={styles.hint}>Edit App.tsx, and the window follows.</Text>
      <Button title={`Pressed ${count} times`} onPress={() => setCount(count + 1)} />
    </View>
  );
}

const styles = StyleSheet.create({
  window: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 16,
    backgroundColor: 'white',
  },
  title: {fontSize: 32, fontWeight: '700', color: '#1f2328'},
  hint: {fontSize: 16, color: '#59636e'},
});
