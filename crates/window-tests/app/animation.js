import {useEffect, useState} from 'react';
import {
  ActivityIndicator,
  Animated,
  AppRegistry,
  Button,
  LayoutAnimation,
  Pressable,
  ScrollView,
  Switch,
  Text,
  useAnimatedValue,
  View,
} from 'react-native';

import {MANY, rowColor} from './list';
import {styles} from './styles';

// The bar at the bottom moves the button to the right, while JavaScript is busy.
// It turns green once JavaScript knows that the button is there.
function MovingButton() {
  const x = useAnimatedValue(0);
  const [arrived, setArrived] = useState(false);
  const [pressed, setPressed] = useState(false);
  const move = () => {
    Animated.timing(x, {toValue: 150, duration: 300, useNativeDriver: true}).start(result =>
      setArrived(result.finished),
    );
    setTimeout(() => {
      const end = Date.now() + 1000;
      while (Date.now() < end);
    }, 50);
  };
  return (
    <View style={[styles.window, {flexDirection: 'column'}]}>
      <Animated.View style={{transform: [{translateX: x}]}}>
        <Pressable
          onPress={() => setPressed(true)}
          style={{width: 50, height: 50, backgroundColor: pressed ? '#0000ff' : '#ff0000'}}
        />
      </Animated.View>
      <Pressable
        onPress={move}
        style={{flex: 1, backgroundColor: arrived ? '#00ff00' : '#000000'}}
      />
    </View>
  );
}

// Boxes that all change in a different way. The black one says that they have.
function Animations() {
  const [done, setDone] = useState(false);
  const progress = useAnimatedValue(0);
  const jump = useAnimatedValue(0);
  const fromJavaScript = useAnimatedValue(20);
  useEffect(() => {
    const config = {toValue: 1, useNativeDriver: true};
    Animated.sequence([
      Animated.timing(progress, {...config, duration: 200}),
      Animated.spring(jump, {...config, stiffness: 500, damping: 30}),
      Animated.timing(fromJavaScript, {toValue: 50, duration: 100, useNativeDriver: false}),
    ]).start(() => setDone(true));
  }, [progress, jump, fromJavaScript]);
  const to = (from, to) => progress.interpolate({inputRange: [0, 1], outputRange: [from, to]});
  const box = style => <Animated.View style={[{width: 20, height: 20}, style]} />;
  return (
    <View style={styles.window}>
      {box({backgroundColor: '#000000', opacity: to(1, 0)})}
      {box({backgroundColor: to('#ff0000', '#0000ff')})}
      {box({backgroundColor: '#ff0000', width: to(20, 60)})}
      {box({backgroundColor: '#00ff00', transform: [{translateY: Animated.multiply(jump, 50)}]})}
      {box({backgroundColor: done ? '#000000' : '#808080'})}
      {box({backgroundColor: '#0000ff', height: fromJavaScript})}
      {box({
        backgroundColor: '#0000ff',
        shadowColor: '#ff0000',
        shadowOffset: {width: 0, height: 30},
        shadowOpacity: to(0, 1),
        shadowRadius: 0,
      })}
    </View>
  );
}

// A blue bar that stays at the top by moving as much as the content scrolls. It's
// rendered all the time meanwhile.
function PinnedBar() {
  const y = useAnimatedValue(0);
  const [count, setCount] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setCount(count => count + 1), 3);
    return () => clearInterval(timer);
  }, []);
  return (
    <Animated.ScrollView
      onScroll={Animated.event([{nativeEvent: {contentOffset: {y}}}], {useNativeDriver: true})}>
      <Animated.View
        style={{
          width: 100 + (count % 2),
          height: 20,
          zIndex: 1,
          backgroundColor: '#0000ff',
          transform: [{translateY: y}],
        }}
      />
      {MANY.slice(0, 200).map(index => (
        <View key={index} style={{height: 20, backgroundColor: rowColor(index)}} />
      ))}
    </Animated.ScrollView>
  );
}

// Shows things on a light and on a dark background.
function OnBoth({children}) {
  return (
    <View style={{flex: 1, flexDirection: 'row'}}>
      {['#ffffff', '#202020'].map(backgroundColor => (
        <View key={backgroundColor} style={{flex: 1, padding: 10, gap: 10, backgroundColor}}>
          {children}
        </View>
      ))}
    </View>
  );
}

function Switches() {
  const colors = {trackColor: {false: '#ffaa00', true: '#00aa00'}, thumbColor: '#ffff00'};
  return (
    <OnBoth>
      {[{}, {disabled: true}, colors].map((props, index) => (
        <View key={index} style={{flexDirection: 'row', gap: 10}}>
          <Switch {...props} />
          <Switch {...props} value />
        </View>
      ))}
    </OnBoth>
  );
}

function Buttons() {
  return (
    <OnBoth>
      <Button title="Save" />
      <Button title="Delete" color="#c01c28" />
      <Button title="Save" disabled />
      <Button title="A title that is too long for a single line" />
      <View style={{flexDirection: 'row', gap: 10}}>
        <Button title="No" />
        <Button title="Yes" />
      </View>
    </OnBoth>
  );
}

// The second and the third are disabled, each in its own way.
function UsedButtons() {
  const [heard, setHeard] = useState([]);
  const hear = what => () => setHeard(heard => [...heard, what]);
  return (
    <View>
      <Button title="Save" onPress={hear('save')} />
      <Button title="Print" onPress={hear('print')} disabled />
      <Button title="Send" onPress={hear('send')} aria-disabled />
      <Button title="x" aria-label="Close" onPress={hear('close')} />
      <Text>{heard.join(' ')}</Text>
    </View>
  );
}

// The second switch stays as it is, and the third is disabled.
function UsedSwitches() {
  const [isOn, setIsOn] = useState(false);
  const [heard, setHeard] = useState([]);
  const hear = what => setHeard(heard => [...heard, what]);
  return (
    <View>
      <Switch
        aria-label="Sound"
        value={isOn}
        onValueChange={setIsOn}
        onChange={({nativeEvent}) => hear(nativeEvent.value)}
      />
      <Switch aria-label="Stuck" value onValueChange={hear} />
      <Switch aria-label="Disabled" disabled onValueChange={hear} />
      <Text>{heard.join(' ')}</Text>
    </View>
  );
}

function StoppedIndicators() {
  return (
    <OnBoth>
      {[{}, {size: 'large'}, {size: 60, color: '#ff0000'}].map((props, index) => (
        <ActivityIndicator key={index} animating={false} hidesWhenStopped={false} {...props} />
      ))}
    </OnBoth>
  );
}

// Each click on the window moves on to the next.
function Indicator() {
  const [index, setIndex] = useState(0);
  const states = [{}, {animating: false, hidesWhenStopped: false}, {animating: false}];
  return (
    <Pressable onPress={() => setIndex(index + 1)} style={{flex: 1}}>
      {index < 3 ? (
        <ActivityIndicator aria-label="Loading" size={60} color="#ff0000" {...states[index]} />
      ) : (
        <Text>Done</Text>
      )}
    </Pressable>
  );
}

// An indicator that's out of view until it's scrolled to. The bar turns green once an
// animation has ended that was never seen.
function IndicatorBelow() {
  const [hasEnded, setHasEnded] = useState(false);
  const x = useAnimatedValue(0);
  useEffect(() => {
    const config = {toValue: 100, duration: 1000, useNativeDriver: true};
    Animated.timing(x, config).start(() => setHasEnded(true));
  }, [x]);
  return (
    <ScrollView>
      <View style={{height: 100, backgroundColor: hasEnded ? '#00ff00' : '#0000ff'}} />
      <Animated.View style={{height: 100, marginTop: 200, transform: [{translateX: x}]}} />
      <ActivityIndicator size={60} color="#ff0000" />
    </ScrollView>
  );
}

// Each click on the bar moves the red box to the other side, and swaps the rest. The bar
// turns green once all of it has ended, and red if the black box was pressed.
function LayoutAnimations() {
  const [isMoved, setIsMoved] = useState(false);
  const [color, setColor] = useState('#0000ff');
  const move = () => {
    const fade = {type: 'linear', property: 'opacity'};
    LayoutAnimation.configureNext(
      {duration: 1000, create: fade, update: {type: 'linear'}, delete: fade},
      () => setColor('#00ff00'),
    );
    setIsMoved(!isMoved);
  };
  const box = {width: 50, height: 20};
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <View style={[box, {marginLeft: isMoved ? 150 : 0, backgroundColor: '#ff0000'}]} />
      <View style={{height: 20, flexDirection: 'row', justifyContent: 'space-between'}}>
        {!isMoved && (
          <Pressable
            onPress={() => setColor('#ff0000')}
            style={[box, {backgroundColor: '#000000'}]}
          />
        )}
        <View />
        {isMoved && <View style={[box, {backgroundColor: '#000000'}]} />}
      </View>
      <Text
        style={{width: isMoved ? 200 : 50, height: 40, lineHeight: 20, backgroundColor: '#ffff00'}}>
        MMM MMM
      </Text>
      <Pressable onPress={move} style={{flex: 1, backgroundColor: color}} />
    </View>
  );
}

AppRegistry.registerComponent('LayoutAnimations', () => LayoutAnimations);
AppRegistry.registerComponent('Buttons', () => Buttons);
AppRegistry.registerComponent('UsedButtons', () => UsedButtons);
AppRegistry.registerComponent('Switches', () => Switches);
AppRegistry.registerComponent('UsedSwitches', () => UsedSwitches);
AppRegistry.registerComponent('StoppedIndicators', () => StoppedIndicators);
AppRegistry.registerComponent('IndicatorBelow', () => IndicatorBelow);
AppRegistry.registerComponent('Indicator', () => Indicator);
AppRegistry.registerComponent('MovingButton', () => MovingButton);
AppRegistry.registerComponent('Animations', () => Animations);
AppRegistry.registerComponent('PinnedBar', () => PinnedBar);
