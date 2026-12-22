// The app the tests in fabric.rs run.

import {useState} from 'react';
import {AppRegistry, StyleSheet, Text, View, useWindowDimensions} from 'react-native';

function App() {
  const [count, setCount] = useState(0);
  const {width} = useWindowDimensions();
  global.setCount = setCount;
  return (
    <View
      style={styles.container}
      onLayout={event => console.log(`laid out ${event.nativeEvent.layout.width} wide`)}>
      <View style={styles.box} />
      <Text style={styles.text}>
        Count: <Text style={styles.count}>{count}</Text>
      </Text>
      <Text style={styles.label}>centered</Text>
      {count > 1 && <View style={styles.extra} />}
      {width < 200 && <View style={styles.narrow} />}
    </View>
  );
}

const styles = StyleSheet.create({
  container: {flex: 1, padding: 10, backgroundColor: 'white'},
  box: {
    width: '50%',
    height: 40,
    backgroundColor: '#1f6feb',
    borderRadius: 8,
    borderTopLeftRadius: 4,
    opacity: 0.5,
  },
  text: {fontSize: 20, color: 'black'},
  count: {fontSize: 24, color: 'red'},
  label: {alignSelf: 'flex-start', textAlign: 'center', padding: 5},
  extra: {height: 5, backgroundColor: 'blue'},
  narrow: {height: 6, backgroundColor: 'green'},
});

AppRegistry.registerComponent('App', () => App);
AppRegistry.registerComponent('Broken', () => () => {
  throw new Error('broken component');
});
