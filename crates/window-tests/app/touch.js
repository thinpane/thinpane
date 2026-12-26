import {useState} from 'react';
import {AppRegistry, PanResponder, Pressable, ScrollView, View} from 'react-native';

// Two buttons side by side, which are green while pressed, and blue once that takes long.
// Each press makes the bar below longer.
function TwoButtons() {
  const [presses, setPresses] = useState(0);
  const [isLong, setLong] = useState(false);
  const button = (
    <Pressable
      onLongPress={() => setLong(true)}
      onPress={() => setPresses(count => count + 1)}
      onPressOut={() => setLong(false)}
      style={({pressed}) => ({
        width: 100,
        height: 100,
        backgroundColor: isLong ? '#0000ff' : pressed ? '#00ff00' : '#ff0000',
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

// A list that begins with a square, which is blue while it's dragged and then moves
// instead of the list.
function DraggedInList() {
  const [distance, setDistance] = useState(null);
  const [responder] = useState(() =>
    PanResponder.create({
      onMoveShouldSetPanResponder: () => true,
      onPanResponderGrant: () => setDistance(0),
      onPanResponderMove: (_, {dy}) => setDistance(dy),
      onPanResponderEnd: () => setDistance(null),
    }),
  );
  return (
    <ScrollView style={{backgroundColor: '#ffffff'}}>
      <View
        {...responder.panHandlers}
        style={{
          width: 50,
          height: 50,
          top: distance ?? 0,
          backgroundColor: distance == null ? '#ff0000' : '#0000ff',
        }}
      />
      <View style={{height: 400}} />
    </ScrollView>
  );
}

AppRegistry.registerComponent('DraggedInList', () => DraggedInList);
AppRegistry.registerComponent('Pinched', () => Pinched);
AppRegistry.registerComponent('TwoButtons', () => TwoButtons);
