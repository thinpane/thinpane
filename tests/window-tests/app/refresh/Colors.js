import {useState} from 'react';
import {Pressable, View} from 'react-native';

function fail() {
  throw new Error('Something is wrong');
}

// Three colors side by side. A click turns the last one from blue to green, and the next
// one turns it red and fails.
export default function Colors({first}) {
  const [presses, setPresses] = useState(0);
  const last = ['#0000ff', '#00ff00', 'red'][presses];
  const press = () => {
    setPresses(presses + 1);
    if (presses === 1) {
      fail();
    }
  };
  return (
    <Pressable onPress={press} style={{flex: 1, flexDirection: 'row'}}>
      {[first, '#ff0000', last].map((backgroundColor, index) => (
        <View key={index} style={{flex: 1, backgroundColor}} />
      ))}
    </Pressable>
  );
}
