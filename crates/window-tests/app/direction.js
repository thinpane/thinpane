import {useState} from 'react';
import {AppRegistry, I18nManager, Pressable, StyleSheet, Switch, Text, View} from 'react-native';

// Things that have a left and a right side.
function Sides() {
  return (
    <View style={styles.window}>
      <View style={styles.row}>
        <View style={[styles.box, {backgroundColor: '#ff0000'}]} />
        <View style={[styles.box, {backgroundColor: '#00ff00'}]} />
        <Text>{I18nManager.isRTL ? 'mirrored' : 'usual'}</Text>
      </View>
      <View style={styles.sides} />
      <View style={styles.start} />
      <View style={styles.row}>
        <Switch />
        <Switch value />
      </View>
      <View style={styles.corner} />
    </View>
  );
}

// Marks at the left and at the start, and a button for each thing an app can choose below.
// It turns blue once that's done.
function Directions() {
  const [chosen, setChosen] = useState(null);
  const buttons = [
    () => I18nManager.forceRTL(true),
    () => I18nManager.allowRTL(false),
    () => I18nManager.swapLeftAndRightInRTL(false),
  ];
  return (
    <View style={{flex: 1}}>
      <View style={[styles.mark, {left: 0}]} />
      <View style={[styles.mark, {start: 0, top: 20}]} />
      <View style={{marginTop: 40}}>
        {buttons.map((choose, index) => (
          <Pressable
            key={index}
            onPress={() => {
              choose();
              setChosen(index);
            }}
            style={{height: 20, backgroundColor: chosen === index ? '#0000ff' : '#cccccc'}}
          />
        ))}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  window: {flex: 1, padding: 10, gap: 10, backgroundColor: '#ffffff'},
  row: {flexDirection: 'row', gap: 10},
  box: {width: 20, height: 20},
  sides: {
    width: 80,
    height: 30,
    marginLeft: 20,
    borderWidth: 2,
    borderLeftWidth: 10,
    borderLeftColor: '#0000ff',
    borderTopRightRadius: 15,
    backgroundColor: '#dddddd',
  },
  start: {width: 80, height: 30, marginStart: 20, borderStartWidth: 10, borderColor: '#ff00ff'},
  corner: {
    position: 'absolute',
    right: 5,
    bottom: 5,
    width: 15,
    height: 15,
    backgroundColor: '#ffaa00',
  },
  mark: {position: 'absolute', width: 20, height: 20, backgroundColor: '#ff0000'},
});

AppRegistry.registerComponent('Sides', () => Sides);
AppRegistry.registerComponent('Directions', () => Directions);
