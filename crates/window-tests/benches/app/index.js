import {useEffect, useMemo, useState} from 'react';
import {AppRegistry, StyleSheet, Text, View} from 'react-native';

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

const MESSAGES = Array.from({length: 26}, (_, index) => index);

// Slightly taller than the largest window it's measured in. It moves up and down
// by 300, 4 at a time.
function Chat({faded}) {
  const [step, setStep] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setStep(previous => (previous + 1) % 150), 1000 / 60);
    return () => clearInterval(timer);
  }, []);
  const messages = useMemo(
    () => MESSAGES.map(index => <Message key={index} index={index} faded={faded} />),
    [faded],
  );
  const top = -4 * Math.min(step, 150 - step);
  return <View style={[styles.chat, {transform: [{translateY: top}]}]}>{messages}</View>;
}

const styles = StyleSheet.create({
  // Each needs a layer of its own.
  faded: {opacity: 0.9},
  clipped: {overflow: 'hidden'},
  chat: {position: 'absolute', top: 0, left: 0, right: 0, padding: 12, gap: 8},
  row: {flexDirection: 'row', alignItems: 'flex-end', gap: 8},
  ownRow: {justifyContent: 'flex-end'},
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
  text: {fontSize: 14, lineHeight: 20, color: '#000000'},
  time: {fontSize: 11, color: '#00000080', alignSelf: 'flex-end'},
});

AppRegistry.registerComponent('Chat', () => Chat);
AppRegistry.registerComponent('FadedChat', () => () => <Chat faded />);
