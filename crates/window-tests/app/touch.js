import {useState} from 'react';
import {AppRegistry, PanResponder, Pressable, View} from 'react-native';

// Two buttons side by side, which are green while pressed. Each press makes the bar
// below longer.
function TwoButtons() {
  const [presses, setPresses] = useState(0);
  const button = (
    <Pressable
      onPress={() => setPresses(count => count + 1)}
      style={({pressed}) => ({
        width: 100,
        height: 100,
        backgroundColor: pressed ? '#00ff00' : '#ff0000',
      })}
    />
  );
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <View style={{flexDirection: 'row'}}>
        {button}
        {button}
      </View>
      <View style={{width: presses * 20, height: 20, backgroundColor: '#0000ff'}} />
    </View>
  );
}

// A bar that becomes as long as two fingers are apart, until one is lifted.
function Pinched() {
  const [length, setLength] = useState(100);
  const [responder] = useState(() =>
    PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onPanResponderMove: ({nativeEvent}, {numberActiveTouches}) => {
        const [first, second] = nativeEvent.touches;
        setLength(numberActiveTouches === 2 ? Math.abs(first.pageX - second.pageX) : 0);
      },
    }),
  );
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}} {...responder.panHandlers}>
      <View style={{width: length, height: 20, backgroundColor: '#0000ff'}} />
    </View>
  );
}

AppRegistry.registerComponent('Pinched', () => Pinched);
AppRegistry.registerComponent('TwoButtons', () => TwoButtons);
