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

// Each is 80 by 80, and 20 from the others.
function Borders() {
  const colors = {
    borderTopColor: '#ff0000',
    borderRightColor: '#00ff00',
    borderBottomColor: '#0000ff',
    borderLeftColor: '#000000',
  };
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, {borderWidth: 10, borderColor: '#0000ff'}]} />
      <View style={[styles.cell, {borderWidth: 10, ...colors}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 40, ...colors}]} />
      <View style={[styles.cell, {borderBottomWidth: 10, borderRightWidth: 20}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 30, borderLeftWidth: 0}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dashed'}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dotted', borderRadius: 20}]} />
      <View style={[styles.cell, {borderBottomWidth: 5, borderStyle: 'dotted'}]} />
      <View style={[styles.cell, {borderWidth: 8, borderColor: '#0000ff80'}]} />
      <View style={[styles.cell, {borderWidth: 6, borderStyle: 'dotted', ...colors}]} />
    </View>
  );
}

function Outlines() {
  const outline = {outlineColor: '#0000ff'};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, outline, {outlineWidth: 5, outlineOffset: 4}]} />
      <View
        style={[styles.cell, outline, {borderRadius: 20, outlineWidth: 3, outlineStyle: 'dashed'}]}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  window: {flex: 1, flexDirection: 'row', backgroundColor: '#ffffff'},
  grid: {flexWrap: 'wrap', alignContent: 'flex-start', gap: 20, padding: 20},
  cell: {width: 80, height: 80, backgroundColor: '#ffff00'},
  pair: {width: 200, height: 200},
  box: {position: 'absolute', width: 100, height: 100},
  red: {left: 20, top: 20, backgroundColor: '#ff0000'},
  blue: {left: 60, top: 60, backgroundColor: '#0000ff'},
});

AppRegistry.registerComponent('Borders', () => Borders);
AppRegistry.registerComponent('Outlines', () => Outlines);
AppRegistry.registerComponent('Stacking', () => Stacking);
