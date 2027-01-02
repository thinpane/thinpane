import {useEffect, useState} from 'react';
import {
  ActivityIndicator,
  Animated,
  AppRegistry,
  FlatList,
  Image,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TurboModuleRegistry,
  View,
  useAnimatedValue,
} from 'react-native';
import Bell from 'lucide-react-native/icons/bell';
import House from 'lucide-react-native/icons/house';
import Settings from 'lucide-react-native/icons/settings';
import {Window} from 'thinpane';

import './terminal';

// Made up, and always the same.
const NAMES = ['Ada', 'Bruno', 'Chiara', 'Dmitri', 'Eleni'];
const COLORS = ['#c03d33', '#4fad2d', '#d09306', '#168acd', '#8544d6'];
const TEXTS = [
  'Did the package arrive?',
  'Yes, this morning. The box was a bit damaged but everything inside is fine, so I kept it.',
  'Great 🎉🎉',
  'I looked at the photos from the lake again and I think we should print the third one, the ' +
    'one with the boat. It would look good above the desk, and the colours are much better than ' +
    'I remembered.',
  'ok',
  'The train leaves at 9:42 from platform 7. Get there a bit earlier, it was full last time 🚆',
  'Can you send me the recipe? Mine never rises the way yours does.',
  'Two eggs, 200 g of flour, a pinch of salt, and leave it alone for an hour. That last part is ' +
    'where everyone goes wrong 😄',
];

function Message({index, faded}) {
  const own = index % 3 === 2;
  const person = (index * 7) % NAMES.length;
  const picture = index % 9 === 4;
  return (
    <View style={[styles.row, own && styles.ownRow, faded && styles.faded]}>
      {!own && (
        <View
          style={[
            styles.avatar,
            {backgroundImage: `linear-gradient(${COLORS[person]}, ${COLORS[(person + 1) % 5]})`},
          ]}>
          <Text style={styles.initial}>{NAMES[person][0]}</Text>
        </View>
      )}
      <View style={[styles.bubble, own ? styles.ownBubble : styles.otherBubble, faded && styles.clipped]}>
        {!own && <Text style={[styles.name, {color: COLORS[person]}]}>{NAMES[person]}</Text>}
        {picture && <View style={styles.picture} />}
        <Text style={styles.text}>{TEXTS[(index * 5) % TEXTS.length]}</Text>
        <Text style={styles.time}>{`${9 + (index % 12)}:${10 + ((index * 13) % 50)}`}</Text>
      </View>
    </View>
  );
}

const MESSAGES = Array.from({length: 500}, (_, index) => index);

function Chat({faded}) {
  return (
    <ScrollView contentContainerStyle={styles.chat}>
      {MESSAGES.map(index => (
        <Message key={index} index={index} faded={faded} />
      ))}
    </ScrollView>
  );
}

const MANY_MESSAGES = Array.from({length: 10000}, (_, index) => index);

function List() {
  return (
    <FlatList
      contentContainerStyle={styles.chat}
      data={MANY_MESSAGES}
      keyExtractor={String}
      renderItem={({item}) => <Message index={item} />}
    />
  );
}

// The benchmark puts one next to the bundle. Each address is loaded on its own.
const {scriptURL} = TurboModuleRegistry.getEnforcing('SourceCode').getConstants();
const PHOTO = scriptURL.replace(/[^/]*$/, 'photo.jpg');

function Photos() {
  return (
    <FlatList
      contentContainerStyle={styles.chat}
      data={MANY_MESSAGES}
      keyExtractor={String}
      renderItem={({item}) => <Image source={{uri: `${PHOTO}?${item}`}} style={styles.photo} />}
    />
  );
}

// Shows the photos when it's pressed, and removes them when it's pressed again.
function PhotosOnPress() {
  const [isShown, setIsShown] = useState(false);
  return (
    <Pressable onPress={() => setIsShown(!isShown)} style={styles.button}>
      {isShown && <Photos />}
    </Pressable>
  );
}

// 200 boxes that turn and fade.
function Turning() {
  const progress = useAnimatedValue(0);
  useEffect(() => {
    const config = {toValue: 1, duration: 1000, useNativeDriver: true};
    Animated.loop(Animated.timing(progress, config)).start();
  }, [progress]);
  const rotate = progress.interpolate({inputRange: [0, 1], outputRange: ['0deg', '360deg']});
  return (
    <View style={styles.turning}>
      {MESSAGES.slice(0, 200).map(index => (
        <Animated.View
          key={index}
          style={[
            styles.avatar,
            {backgroundColor: COLORS[index % 5], borderRadius: 8},
            {opacity: progress, transform: [{rotate}]},
          ]}
        />
      ))}
    </View>
  );
}

function Indicator() {
  return <ActivityIndicator size="large" style={{flex: 1}} />;
}

const styles = StyleSheet.create({
  // Each needs a layer of its own.
  faded: {opacity: 0.9},
  clipped: {overflow: 'hidden'},
  chat: {padding: 12, gap: 8},
  row: {flexDirection: 'row', alignItems: 'flex-end', gap: 8},
  ownRow: {justifyContent: 'flex-end'},
  turning: {flexDirection: 'row', flexWrap: 'wrap', gap: 10, padding: 10},
  avatar: {
    width: 36,
    height: 36,
    borderRadius: 18,
    alignItems: 'center',
    justifyContent: 'center',
  },
  initial: {color: 'white', fontSize: 16, fontWeight: 'bold'},
  bubble: {
    maxWidth: '70%',
    borderRadius: 16,
    paddingHorizontal: 12,
    paddingVertical: 8,
    boxShadow: '0 1px 3px #00000040',
  },
  otherBubble: {backgroundColor: '#ffffff', borderBottomLeftRadius: 4},
  ownBubble: {backgroundColor: '#e1ffc7', borderBottomRightRadius: 4},
  name: {fontSize: 13, fontWeight: 'bold'},
  picture: {
    width: 280,
    height: 160,
    marginVertical: 4,
    borderRadius: 12,
    backgroundImage: 'linear-gradient(30deg, #f6d365, #fda085 40%, #5b86e5)',
  },
  photo: {width: 640, height: 480},
  button: {flex: 1, margin: 20, backgroundColor: '#eeeeee'},
  text: {fontSize: 14, lineHeight: 20, color: '#000000'},
  time: {fontSize: 11, color: '#00000080', alignSelf: 'flex-end'},
});

// Clicks in the left half open windows with a chat each, and in the right half close them all.
function Windows() {
  const [count, setCount] = useState(0);
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      <Pressable
        onPress={() => setCount(count + 1)}
        style={{flex: 1, backgroundColor: '#168acd'}}
      />
      <Pressable onPress={() => setCount(0)} style={{flex: 1, backgroundColor: '#c03d33'}} />
      {Array.from({length: count}, (_, index) => (
        <Window key={index} width={1000} height={800}>
          <Chat />
        </Window>
      ))}
    </View>
  );
}

const ICONS = [Bell, House, Settings];

// All of them at once, 40 in each row.
function Icons() {
  return (
    <ScrollView>
      {Array.from({length: 100}, (_, row) => (
        <View key={row} style={{flexDirection: 'row'}}>
          {Array.from({length: 40}, (_, index) => {
            const Icon = ICONS[(row + index) % ICONS.length];
            return <Icon key={index} size={24} color={COLORS[index % COLORS.length]} />;
          })}
        </View>
      ))}
    </ScrollView>
  );
}

AppRegistry.registerComponent('Icons', () => Icons);
AppRegistry.registerComponent('Chat', () => Chat);
AppRegistry.registerComponent('FadedChat', () => () => <Chat faded />);
AppRegistry.registerComponent('BlurredChat', () => () => (
  <View style={{flex: 1}}>
    <Chat />
    <View
      pointerEvents="none"
      style={{
        position: 'absolute',
        width: '100%',
        height: 200,
        backgroundColor: '#ffffff80',
        backdropFilter: 'blur(16px)',
      }}
    />
  </View>
));
AppRegistry.registerComponent('List', () => List);
AppRegistry.registerComponent('Photos', () => Photos);
AppRegistry.registerComponent('PhotosOnPress', () => PhotosOnPress);
AppRegistry.registerComponent('Windows', () => Windows);
AppRegistry.registerComponent('Turning', () => Turning);
AppRegistry.registerComponent('Indicator', () => Indicator);
AppRegistry.registerComponent('IndicatorBelow', () => () => (
  <ScrollView>
    <Chat />
    <ActivityIndicator />
  </ScrollView>
));
