import {useRef, useState} from 'react';
import {AppRegistry, Pressable, ScrollView, View} from 'react-native';

import {RAINBOW, styles} from './styles';

// On the left a vertical ScrollView with another inside, and on the right a
// horizontal one, with a border, round corners and a button at the end.
function Scrolling() {
  const [pressed, setPressed] = useState(false);
  const boxes = style =>
    RAINBOW.map(color => <View key={color} style={[style, {backgroundColor: color}]} />);
  return (
    <View style={[styles.window, {flexDirection: 'row', gap: 20, padding: 20}]}>
      <ScrollView style={styles.scrollView}>
        <ScrollView style={{height: 100, margin: 10}}>{boxes({height: 30})}</ScrollView>
        {boxes({height: 40, marginHorizontal: 20})}
      </ScrollView>
      <ScrollView horizontal style={[styles.scrollView, {borderWidth: 10, borderRadius: 40}]}>
        {boxes({width: 50})}
        <Pressable
          onPress={() => setPressed(true)}
          style={{width: 100, backgroundColor: pressed ? '#ffffff' : '#808080'}}
        />
      </ScrollView>
    </View>
  );
}

// The button first adds two gray rows before the others, which stay in place,
// and then scrolls to them. It's green once the app knows that the view scrolled
// by as much as was added.
function History() {
  const scrollView = useRef(null);
  const [rows, setRows] = useState(RAINBOW);
  const [offset, setOffset] = useState(60);
  const onPress = () =>
    rows === RAINBOW
      ? setRows(['#808080', '#c0c0c0', ...RAINBOW])
      : scrollView.current.scrollTo({y: 0});
  return (
    <View style={[styles.window, {flexDirection: 'row', gap: 20, padding: 20}]}>
      <ScrollView
        ref={scrollView}
        contentOffset={{x: 0, y: 60}}
        maintainVisibleContentPosition={{minIndexForVisible: 0}}
        onScroll={event => setOffset(event.nativeEvent.contentOffset.y)}
        style={styles.scrollView}>
        {rows.map(color => (
          <View key={color} style={{height: 40, backgroundColor: color}} />
        ))}
      </ScrollView>
      <Pressable
        onPress={onPress}
        style={{width: 100, backgroundColor: offset === 140 ? '#00ff00' : '#0000ff'}}
      />
    </View>
  );
}

AppRegistry.registerComponent('Scrolling', () => Scrolling);
AppRegistry.registerComponent('History', () => History);
