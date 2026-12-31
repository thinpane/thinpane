import {useRef, useState} from 'react';
import {Animated, AppRegistry, Modal, PlatformColor, Pressable, Text, View} from 'react-native';
import Dot from './components/DotNativeComponent';
import Plot from './components/PlotNativeComponent';

// Plots of 100 by 40. The one at the top changes with each click: the first swaps its dots, the
// second takes one out of the plot in it, the third makes it narrower than its dots, and the
// last takes them all away.
function Plots() {
  const [count, setCount] = useState(0);
  const dots = [
    <Dot key="red" color="#ff0000" size={20} />,
    <Dot key="blue" color="#0000ff" size={40} />,
  ];
  return (
    <Pressable
      onPress={() => setCount(count + 1)}
      style={{flex: 1, alignItems: 'flex-start', backgroundColor: '#ffffff'}}>
      <Plot
        style={{width: count < 3 ? 100 : 30, height: 40, backgroundColor: '#ffff00'}}>
        {count < 4 && (
          <>
            {count === 0 ? dots : dots.toReversed()}
            <Plot>{count < 2 && <Dot color="#00ff00" size={10} />}</Plot>
            <Text>This isn't for plots</Text>
          </>
        )}
      </Plot>
      <Plot style={{width: 100, height: 40, borderRadius: 20, overflow: 'hidden'}}>
        <Dot color={PlatformColor('AccentColor')} size={40} />
      </Plot>
      <View>
        <Dot color="#ff0000" size={20} />
      </View>
    </Pressable>
  );
}

// Has a dot that grows from 20 to 40 when it's clicked, without React.
const AnimatedDot = Animated.createAnimatedComponent(Dot);

function GrowingDot() {
  const size = useRef(new Animated.Value(20)).current;
  const grow = () =>
    Animated.timing(size, {toValue: 40, duration: 100, useNativeDriver: false}).start();
  return (
    <Pressable onPress={grow} style={{flex: 1, backgroundColor: '#ffffff'}}>
      <Plot style={{flex: 1}}>
        <AnimatedDot color="#0000ff" size={size} />
      </Plot>
    </Pressable>
  );
}

// A window full of a dot, which fades when it's clicked.
function FadingPlot() {
  const [isOpen, setIsOpen] = useState(true);
  return (
    <Modal visible={isOpen} animationType="fade">
      <Pressable onPress={() => setIsOpen(false)} style={{flex: 1}}>
        <Plot style={{flex: 1}}>
          <Dot color="#0000ff" size={200} />
        </Plot>
      </Pressable>
    </Modal>
  );
}

AppRegistry.registerComponent('Plots', () => Plots);
AppRegistry.registerComponent('GrowingDot', () => GrowingDot);
AppRegistry.registerComponent('FadingPlot', () => FadingPlot);
