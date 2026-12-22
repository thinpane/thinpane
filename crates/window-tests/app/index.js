// The apps the tests in tests/ open, one for each.

import {useState} from 'react';
import {AppRegistry, Pressable, StyleSheet, View} from 'react-native';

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

// A box that reaches out of its parent on all sides but the left.
function Clipping() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.overflowing, child]} />
    </View>
  );
  const clips = {overflow: 'hidden'};
  return (
    <View style={[styles.window, styles.grid]}>
      {cell()}
      {cell(clips)}
      {cell([clips, {borderRadius: 40}])}
      {cell([clips, {borderRadius: 30, borderWidth: 10, borderLeftWidth: 20}])}
      {cell([clips, {borderRadius: 30, opacity: 0.5, outlineWidth: 4}])}
      {cell([clips, {borderRadius: 40}], {
        overflow: 'hidden',
        borderRadius: 20,
        borderWidth: 5,
        borderColor: '#0000ff',
      })}
    </View>
  );
}

// A button that's half cut off, in front of another that fills the window. Both
// change color once pressed.
function ClippedButton() {
  const [pressed, setPressed] = useState({});
  const button = (name, style) => (
    <Pressable
      onPress={() => setPressed({...pressed, [name]: true})}
      style={[style, {backgroundColor: pressed[name] ? '#00ff00' : '#ffffff'}]}
    />
  );
  return (
    <View style={styles.window}>
      {button('behind', StyleSheet.absoluteFill)}
      <View style={{width: 100, height: 100, overflow: 'hidden'}}>
        {button('front', {width: 200, height: 100})}
      </View>
    </View>
  );
}

// Each view turns around its middle, and has a red box in its top left corner.
function Transforms() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.corner, child]} />
    </View>
  );
  const flipped = {transform: [{rotateY: '180deg'}]};
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell({transform: [{translateX: 10}, {translateY: '-25%'}]})}
      {cell({transform: [{scale: 1.25}, {scaleX: -1}]})}
      {cell({transform: [{rotate: '30deg'}], borderWidth: 5, borderRadius: 20})}
      {cell({transform: [{skewX: '20deg'}]})}
      {cell({transform: [{rotate: '45deg'}], transformOrigin: 'top left'})}
      {cell({transform: [{rotate: '30deg'}], overflow: 'hidden'}, {left: -10, top: -10})}
      {cell({transform: [{rotate: '30deg'}], opacity: 0.5}, {transform: [{rotate: '-30deg'}]})}
      {cell(flipped)}
      {cell({backfaceVisibility: 'hidden', transform: [{scaleX: -1}]})}
      {cell([flipped, {backfaceVisibility: 'hidden'}])}
    </View>
  );
}

// A long button that's turned upright. It's red until it's pressed in its right
// half, which is at the bottom.
function TurnedButton() {
  const [pressed, setPressed] = useState(false);
  return (
    <View style={[styles.window, {alignItems: 'center', justifyContent: 'center'}]}>
      <Pressable
        onPress={event => setPressed(event.nativeEvent.locationX > 100)}
        style={{
          width: 160,
          height: 40,
          transform: [{rotate: '90deg'}],
          backgroundColor: pressed ? '#00ff00' : '#ff0000',
        }}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  window: {flex: 1, flexDirection: 'row', backgroundColor: '#ffffff'},
  grid: {flexWrap: 'wrap', alignContent: 'flex-start', gap: 20, padding: 20},
  cell: {width: 80, height: 80, backgroundColor: '#ffff00'},
  corner: {width: 30, height: 30, backgroundColor: '#ff0000'},
  overflowing: {top: 20, left: 20, width: 80, height: 80, backgroundColor: '#ff0000'},
  pair: {width: 200, height: 200},
  box: {position: 'absolute', width: 100, height: 100},
  red: {left: 20, top: 20, backgroundColor: '#ff0000'},
  blue: {left: 60, top: 60, backgroundColor: '#0000ff'},
});

AppRegistry.registerComponent('Borders', () => Borders);
AppRegistry.registerComponent('Clipping', () => Clipping);
AppRegistry.registerComponent('ClippedButton', () => ClippedButton);
AppRegistry.registerComponent('Outlines', () => Outlines);
AppRegistry.registerComponent('Stacking', () => Stacking);
AppRegistry.registerComponent('Transforms', () => Transforms);
AppRegistry.registerComponent('TurnedButton', () => TurnedButton);
