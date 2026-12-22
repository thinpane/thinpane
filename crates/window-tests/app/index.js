// The apps the tests in tests/ open, one for each.

import {AppRegistry, StyleSheet, View} from 'react-native';

// Two pairs of overlapping boxes. The red one is first in both, but in the pair
// on the right it's raised.
function Stacking() {
  const pair = zIndex => (
    <View style={styles.pair}>
      <View style={[styles.box, styles.red, {zIndex}]} />
      <View style={[styles.box, styles.blue]} />
    </View>
  );
  return (
    <View style={styles.window}>
      {pair(undefined)}
      {pair(1)}
    </View>
  );
}

const styles = StyleSheet.create({
  window: {flex: 1, flexDirection: 'row', backgroundColor: '#ffffff'},
  pair: {width: 200, height: 200},
  box: {position: 'absolute', width: 100, height: 100},
  red: {left: 20, top: 20, backgroundColor: '#ff0000'},
  blue: {left: 60, top: 60, backgroundColor: '#0000ff'},
});

AppRegistry.registerComponent('Stacking', () => Stacking);
