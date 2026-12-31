import {useRef, useState} from 'react';
import {
  Animated,
  AppRegistry,
  FlatList,
  Pressable,
  RefreshControl,
  ScrollView,
  TextInput,
  useAnimatedValue,
  View,
} from 'react-native';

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

// Rows that go white when they're pressed, and next to them views whose scrollbars stay: a
// list that's upside down, and one that scrolls both ways and is dark. Pressing that shows
// the scrollbar of the first for a moment. The last is a field.
function Scrollbars() {
  const scrollView = useRef(null);
  const [pressed, setPressed] = useState(null);
  const row = (color, onPress) => (
    <Pressable key={color} onPress={onPress} style={{height: 60, backgroundColor: color}} />
  );
  return (
    <View style={[styles.window, {gap: 20, padding: 20}]}>
      <ScrollView ref={scrollView} style={{width: 90}}>
        {RAINBOW.map(color => row(color === pressed ? '#ffffff' : color, () => setPressed(color)))}
      </ScrollView>
      <FlatList
        data={RAINBOW}
        inverted
        keyExtractor={String}
        persistentScrollbar
        renderItem={({item}) => row(item)}
        style={{width: 90}}
      />
      <ScrollView
        contentContainerStyle={{width: 300, height: 400}}
        indicatorStyle="white"
        persistentScrollbar
        style={{width: 90, backgroundColor: '#303030'}}>
        <Pressable
          onPress={() => scrollView.current.flashScrollIndicators()}
          style={{width: 300, height: 400}}
        />
      </ScrollView>
      <TextInput
        defaultValue={Array.from({length: 30}, (_, line) => `Line ${line}`).join('\n')}
        multiline
        style={{width: 90, height: 200, color: '#000000', backgroundColor: '#eeeeee'}}
      />
    </View>
  );
}

// Rows that get darker by one step each. A press scrolls to number 100. The square is green
// once two animations have ended.
function Glides() {
  const scrollView = useRef(null);
  const [ended, setEnded] = useState(0);
  return (
    <View style={styles.window}>
      <ScrollView
        ref={scrollView}
        onMomentumScrollEnd={() => setEnded(count => count + 1)}
        showsVerticalScrollIndicator={false}>
        <Pressable onPress={() => scrollView.current.scrollTo({y: 400})}>
          {Array.from({length: 256}, (_, row) => (
            <View
              key={row}
              style={{height: 4, backgroundColor: `rgb(${255 - row}, ${255 - row}, ${255 - row})`}}
            />
          ))}
        </Pressable>
      </ScrollView>
      <View style={[styles.corner, {alignSelf: 'flex-end'}, ended === 2 && {backgroundColor: '#00ff00'}]} />
    </View>
  );
}

// A view with a page for each color, and items that stop in the middle of theirs. The square
// is green while the first one is known to be on the second page.
function Pages() {
  const [page, setPage] = useState(0);
  return (
    <View style={[styles.window, {gap: 20, padding: 20}]}>
      <ScrollView
        onMomentumScrollEnd={({nativeEvent: {contentOffset, layoutMeasurement}}) =>
          setPage(contentOffset.y / layoutMeasurement.height)
        }
        pagingEnabled
        style={{width: 100}}>
        {RAINBOW.map(color => (
          <View key={color} style={{height: 200, backgroundColor: color}} />
        ))}
      </ScrollView>
      <ScrollView
        horizontal
        decelerationRate="fast"
        snapToAlignment="center"
        snapToInterval={80}
        style={{width: 200}}>
        {RAINBOW.map(color => (
          <View key={color} style={{width: 80, backgroundColor: color}} />
        ))}
      </ScrollView>
      <View style={[styles.corner, page === 1 && {backgroundColor: '#00ff00'}]} />
    </View>
  );
}

// A list with rows that go green when pressed, and a bar that gets longer each time it
// refreshes, which goes on until the bar is pressed. It starts a moment later each time.
function Pulled() {
  const [refreshes, setRefreshes] = useState(0);
  const [refreshing, setRefreshing] = useState(false);
  const [pressed, setPressed] = useState(null);
  const refresh = () => {
    setRefreshes(count => count + 1);
    setTimeout(() => setRefreshing(true), refreshes * 50);
  };
  const row = ({item}) => (
    <Pressable
      onPress={() => setPressed(item)}
      style={{height: 60, backgroundColor: pressed === item ? '#00ff00' : item}}
    />
  );
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <FlatList
        data={RAINBOW}
        extraData={pressed}
        keyExtractor={color => color}
        onRefresh={refresh}
        refreshing={refreshing}
        renderItem={row}
      />
      <Pressable onPress={() => setRefreshing(false)} style={{height: 20}}>
        <View style={{width: refreshes * 20, height: 20, backgroundColor: '#0000ff'}} />
      </Pressable>
    </View>
  );
}

// Lists that refresh in different ways. Pressing a row starts or stops it. The second has
// only iOS's color, and the last an animated style.
function Refreshing() {
  const [refreshing, setRefreshing] = useState(false);
  const left = useAnimatedValue(20);
  const rows = RAINBOW.map(color => (
    <Pressable
      key={color}
      onPress={() => setRefreshing(!refreshing)}
      style={{height: 60, backgroundColor: color}}
    />
  ));
  const control = props => <RefreshControl refreshing={refreshing} title="Refreshing" {...props} />;
  const large = {size: 'large', progressBackgroundColor: '#202020', colors: ['#00ff00']};
  return (
    <View style={styles.window}>
      <FlatList
        data={rows}
        onRefresh={() => {}}
        refreshing={refreshing}
        renderItem={({item}) => item}
        style={{width: 80, flexGrow: 0}}
      />
      <ScrollView refreshControl={control({tintColor: '#ffffff'})} style={{marginLeft: 20}}>
        {rows}
      </ScrollView>
      <Animated.ScrollView
        refreshControl={control({...large, progressViewOffset: 30})}
        style={{marginLeft: left}}>
        {rows}
      </Animated.ScrollView>
    </View>
  );
}

// Pressing the button scrolls by 20, the first time at once and then over a few frames. It's
// blue once that's done, and green after the press.
function ScrolledByPress() {
  const scrollView = useRef(null);
  const target = useRef(0);
  const [color, setColor] = useState('#ff0000');
  const scroll = () => {
    const animated = target.current > 0;
    target.current += 20;
    scrollView.current.scrollTo({y: target.current, animated});
  };
  const onScroll = event => {
    if (event.nativeEvent.contentOffset.y === target.current) {
      setColor('#0000ff');
    }
  };
  return (
    <ScrollView ref={scrollView} onScroll={onScroll} style={styles.scrollView}>
      <Pressable
        onPressIn={scroll}
        onPress={() => setColor('#00ff00')}
        style={{height: 400, backgroundColor: color}}
      />
    </ScrollView>
  );
}

AppRegistry.registerComponent('ScrolledByPress', () => ScrolledByPress);
AppRegistry.registerComponent('Pages', () => Pages);
AppRegistry.registerComponent('Glides', () => Glides);
AppRegistry.registerComponent('Scrollbars', () => Scrollbars);
AppRegistry.registerComponent('Scrolling', () => Scrolling);
AppRegistry.registerComponent('History', () => History);
AppRegistry.registerComponent('Pulled', () => Pulled);
AppRegistry.registerComponent('Refreshing', () => Refreshing);
