import {useRef, useState} from 'react';
import {
  AppRegistry,
  FlatList,
  I18nManager,
  Pressable,
  ScrollView,
  StyleSheet,
  Switch,
  Text,
  TextInput,
  View,
} from 'react-native';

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

// Texts and inputs in both directions, first in the app's and then in the other one.
function AlignedTexts() {
  const texts = ['Hello', 'مرحبا', 'שלום\nHello'];
  const alignments = [undefined, 'left', 'right', 'center'];
  return (
    <View style={styles.texts}>
      {[undefined, I18nManager.isRTL ? 'ltr' : 'rtl'].map((direction, index) => (
        <View key={index} style={{flex: 1, direction, gap: 5}}>
          {texts.map(text => (
            <Text key={text} style={styles.text}>
              {text}
            </Text>
          ))}
          {alignments.map(textAlign => (
            <Text key={textAlign} style={[styles.text, {textAlign}]}>
              {textAlign ?? 'none'}
            </Text>
          ))}
          <TextInput defaultValue="Hello" style={styles.text} />
          <TextInput defaultValue="שלום" style={styles.text} />
          <TextInput placeholder="Name" multiline style={styles.text} />
        </View>
      ))}
    </View>
  );
}

// Without any text, so that it looks the same in a mirror: a list, a view with space left,
// pages, and one that scrolls both ways. Each press on the bar at the bottom does something
// else with the list.
function ScrollingViews() {
  const list = useRef(null);
  const [items, setItems] = useState(Array.from({length: 40}, (_, index) => index));
  const [presses, setPresses] = useState(0);
  const actions = [
    () => setItems([-1, ...items]),
    () => list.current.scrollToIndex({index: 10, animated: false}),
    () => list.current.scrollToOffset({offset: 45}),
    () => list.current.scrollToEnd(),
  ];
  const press = () => {
    actions[presses]();
    setPresses(presses + 1);
  };
  const box = (width, hue) => (
    <View key={hue} style={{width, backgroundColor: `hsl(${hue}, 100%, 50%)`}} />
  );
  return (
    <View style={styles.lists}>
      <FlatList
        data={items}
        horizontal
        keyExtractor={String}
        maintainVisibleContentPosition={{minIndexForVisible: 0}}
        persistentScrollbar
        ref={list}
        renderItem={({item}) => box(30, (item * 50 + 360) % 360)}
        style={{height: 40, flexGrow: 0}}
      />
      <ScrollView horizontal style={[styles.bordered, {height: 40}]}>
        {[0, 120].map(hue => box(40, hue))}
      </ScrollView>
      <ScrollView horizontal pagingEnabled style={{height: 40, flexGrow: 0}}>
        {[0, 60, 120, 180].map(hue => box(220, hue))}
      </ScrollView>
      <ScrollView
        contentContainerStyle={{width: 300}}
        persistentScrollbar
        style={[styles.bordered, {height: 70}]}>
        {[0, 60, 120, 180, 240].map(hue => (
          <View key={hue} style={{height: 40, paddingStart: 20, backgroundColor: '#dddddd'}}>
            <View style={{height: 20, width: 40}}>{box(40, hue)}</View>
            <View style={{height: 20, width: 200, backgroundColor: `hsl(${hue}, 50%, 50%)`}} />
          </View>
        ))}
      </ScrollView>
      <Pressable
        onPress={press}
        style={{height: 20, backgroundColor: ['#000000', '#888888'][presses % 2]}}
      />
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
  texts: {flex: 1, flexDirection: 'row', gap: 10, padding: 5, backgroundColor: '#ffffff'},
  text: {backgroundColor: '#dddddd', padding: 0},
  lists: {flex: 1, gap: 5, padding: 10, backgroundColor: '#ffffff'},
  bordered: {
    flexGrow: 0,
    borderColor: '#404040',
    borderStartWidth: 6,
    borderEndWidth: 2,
    paddingStart: 8,
    backgroundColor: '#dddddd',
  },
  mark: {position: 'absolute', width: 20, height: 20, backgroundColor: '#ff0000'},
});

AppRegistry.registerComponent('Sides', () => Sides);
AppRegistry.registerComponent('AlignedTexts', () => AlignedTexts);
AppRegistry.registerComponent('ScrollingViews', () => ScrollingViews);
AppRegistry.registerComponent('Directions', () => Directions);
