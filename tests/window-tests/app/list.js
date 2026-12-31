import {LegendList} from '@legendapp/list/react-native';
import {useRef, useState} from 'react';
import {AppRegistry, FlatList, Pressable, SectionList, View} from 'react-native';

import {styles} from './styles';

// The tests read which row is where from its color.
export const rowColor = index => `rgb(${index % 256}, ${Math.floor(index / 256)}, 200)`;

export const MANY = Array.from({length: 10000}, (_, index) => index);

// 10,000 rows, with a button to go to the middle and another to the end. On the
// right is the color of the first row that the list says is visible.
function LongList() {
  const list = useRef(null);
  const [first, setFirst] = useState(0);
  const button = (color, onPress) => (
    <Pressable onPress={onPress} style={{width: 50, backgroundColor: color}} />
  );
  return (
    <View style={styles.window}>
      <FlatList
        ref={list}
        data={MANY}
        getItemLayout={(_, index) => ({index, length: 20, offset: 20 * index})}
        keyExtractor={String}
        onViewableItemsChanged={({viewableItems}) => setFirst(viewableItems[0]?.index ?? 0)}
        renderItem={({item}) => <View style={{height: 20, backgroundColor: rowColor(item)}} />}
        style={styles.rows}
      />
      {button('#00ff00', () => list.current.scrollToIndex({index: 5000, viewPosition: 0.5}))}
      {button('#ff0000', () => list.current.scrollToEnd())}
      <View style={{width: 50, backgroundColor: rowColor(first)}} />
    </View>
  );
}

// Messages of different heights, the newest at the bottom. More older ones are
// added when scrolling to the top. The button adds a new one, and has its color.
function Messages() {
  const [messages, setMessages] = useState(() => MANY.slice(981, 1001).reverse());
  const addOlder = () =>
    setMessages(messages => {
      const oldest = messages.at(-1);
      return [...messages, ...MANY.slice(oldest - 20, oldest).reverse()];
    });
  return (
    <View style={styles.window}>
      <FlatList
        inverted
        data={messages}
        keyExtractor={String}
        maintainVisibleContentPosition={{minIndexForVisible: 0}}
        onEndReached={addOlder}
        renderItem={({item}) => (
          <View style={{height: 20 + 10 * (item % 3), backgroundColor: rowColor(item)}} />
        )}
        style={styles.rows}
      />
      <Pressable
        onPress={() => setMessages(messages => [messages[0] + 1, ...messages])}
        style={{width: 50, backgroundColor: rowColor(messages[0])}}
      />
    </View>
  );
}

// Messages of different heights in a list that isn't inverted, the newest at the bottom. The
// button adds 20 older ones, and has the color of the oldest.
function LegendMessages() {
  const [oldest, setOldest] = useState(960);
  return (
    <View style={styles.window}>
      <LegendList
        alignItemsAtEnd
        data={MANY.slice(oldest, 1001)}
        initialScrollAtEnd
        keyExtractor={String}
        maintainVisibleContentPosition
        renderItem={({item}) => (
          <View style={{height: 20 + 10 * (item % 3), backgroundColor: rowColor(item)}} />
        )}
        style={styles.rows}
      />
      <Pressable
        onPress={() => setOldest(oldest - 20)}
        style={{width: 50, backgroundColor: rowColor(oldest)}}
      />
    </View>
  );
}

// Sections of five rows, with headers that stick.
const sections = Array.from({length: 200}, (_, section) => ({
  color: `rgb(${section}, 100, 0)`,
  data: MANY.slice(section * 5, section * 5 + 5),
}));

function Sections({inverted}) {
  return (
    <SectionList
      inverted={inverted}
      keyExtractor={String}
      renderItem={({item}) => <View style={{height: 20, backgroundColor: rowColor(item)}} />}
      renderSectionHeader={({section}) => (
        <View style={{height: 20, backgroundColor: section.color}} />
      )}
      sections={sections}
      stickySectionHeadersEnabled
    />
  );
}

AppRegistry.registerComponent('LegendMessages', () => LegendMessages);
AppRegistry.registerComponent('LongList', () => LongList);
AppRegistry.registerComponent('Messages', () => Messages);
AppRegistry.registerComponent('Sections', () => Sections);
AppRegistry.registerComponent('InvertedSections', () => () => <Sections inverted />);
