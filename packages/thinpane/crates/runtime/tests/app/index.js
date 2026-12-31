// The app the tests in fabric.rs run.

import {useEffect, useRef, useState} from 'react';
import * as ReactNative from 'react-native';
import {
  AccessibilityInfo,
  AppRegistry,
  AppState,
  Appearance,
  Image,
  LayoutAnimation,
  Linking,
  PlatformColor,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
  useColorScheme,
  useWindowDimensions,
} from 'react-native';
import Label from './LabelNativeComponent';
import resolveAssetSource from 'react-native/Libraries/Image/resolveAssetSource';

function App() {
  const [count, setCount] = useState(0);
  const {width} = useWindowDimensions();
  global.setCount = setCount;
  return (
    <View
      style={styles.container}
      onLayout={event => console.log(`laid out ${event.nativeEvent.layout.width} wide`)}>
      <View style={styles.box} />
      <Text style={styles.text}>
        Count: <Text style={styles.count}>{count}</Text>
      </Text>
      <Text style={styles.label}>centered</Text>
      {count > 1 && <View style={styles.extra} />}
      {width < 200 && <View style={styles.narrow} />}
    </View>
  );
}

function CutText() {
  const cut = (numberOfLines, ellipsizeMode) => (
    <Text numberOfLines={numberOfLines} ellipsizeMode={ellipsizeMode} style={{lineHeight: 20}}>
      {'one\ntwo\nthree'}
    </Text>
  );
  return (
    <>
      {cut(1)}
      {cut(1, 'head')}
      {cut(1, 'middle')}
      {cut(1, 'clip')}
      {cut(2)}
    </>
  );
}

function StyledText() {
  return (
    <Text style={{textTransform: 'uppercase', textShadowRadius: 2}}>
      one{' '}
      <Text
        style={{
          backgroundColor: '#ff0000',
          opacity: 0.5,
          textDecorationLine: 'underline line-through',
          fontVariant: ['tabular-nums', 'stylistic-twenty'],
        }}>
        two
      </Text>
    </Text>
  );
}

function NestedText() {
  return (
    <Text
      onPress={event => console.log(`outer ${event.nativeEvent.locationX}`)}
      style={{lineHeight: 20, padding: 10}}>
      {'outer\n'}
      <Text onPress={event => console.log(`inner ${event.nativeEvent.locationX}`)}>
        {'inner\n'}
        <Text>deeper</Text>
      </Text>
    </Text>
  );
}

function TextLayouts() {
  const [numberOfLines, setNumberOfLines] = useState(1);
  global.setNumberOfLines = setNumberOfLines;
  const logLines = ({nativeEvent}) => {
    const lines = nativeEvent.lines.map(({text, x, y, height}) => [text, x, y, height]);
    console.log(`lines ${JSON.stringify(lines)}`);
  };
  return (
    <>
      <Text onTextLayout={logLines} style={{lineHeight: 20}}>
        {'one\ntwo'}
      </Text>
      <View style={{flexDirection: 'row', alignItems: 'baseline'}}>
        <Text style={{fontSize: 40}}>large</Text>
        <Text style={{fontSize: 10}}>small</Text>
      </View>
      <Text numberOfLines={numberOfLines} style={{height: 60}}>
        {'one\ntwo'}
      </Text>
      <Text adjustsFontSizeToFit numberOfLines={1} style={{fontSize: 40, width: 100}}>
        too long to fit
      </Text>
      <Text
        adjustsFontSizeToFit
        minimumFontScale={0.9}
        numberOfLines={1}
        style={{fontSize: 40, width: 100}}>
        too long to fit
      </Text>
      <Text style={{height: 100, lineHeight: 20, textAlignVertical: 'bottom'}}>
        <Text onPress={() => console.log('pressed')}>one</Text>
        <View style={{width: 10, height: 10, backgroundColor: '#ff0000'}} />
      </Text>
      <Text style={{width: 100, direction: 'rtl'}}>one</Text>
    </>
  );
}

// The outer view hears of everything, and each logs what enters and leaves it.
function Hovered() {
  const log = name => event => {
    const {button, buttons, offsetX, ctrlKey} = event.nativeEvent;
    const keys = ctrlKey ? ' with Ctrl' : '';
    console.log(`${name} at ${offsetX}, button ${button} of ${buttons}${keys}`);
  };
  const box = (name, children) => (
    <View
      onPointerEnter={() => console.log(`into ${name}`)}
      onPointerLeave={() => console.log(`out of ${name}`)}
      style={styles.button}>
      {children}
    </View>
  );
  return (
    <View
      onPointerMove={log('move')}
      onPointerDown={log('down')}
      onPointerUp={log('up')}
      onClick={log('click')}
      onPointerCancel={() => console.log('cancel')}>
      {box('first', box('inside'))}
      {box('second')}
    </View>
  );
}

// Says which touches changed, which are on the same view, and which there are.
function Fingers() {
  const log = name => ({nativeEvent}) => {
    const {changedTouches, targetTouches, touches} = nativeEvent;
    const lists = [changedTouches, targetTouches, touches].map(list =>
      Array.from(list, touch => ` ${touch.identifier}`).sort().join(''),
    );
    console.log(`${name}:${lists.join(' |')}`);
  };
  const box = name => (
    <View
      onTouchStart={log(`${name} start`)}
      onTouchMove={log(`${name} move`)}
      onTouchEnd={log(`${name} end`)}
      onTouchCancel={log(`${name} cancel`)}
      style={styles.button}
    />
  );
  return (
    <>
      {box('first')}
      {box('second')}
    </>
  );
}

function Keys() {
  const log = name => ({nativeEvent}) => {
    const {key, code, ctrlKey, repeat} = nativeEvent;
    const extra = `${ctrlKey ? ' with Ctrl' : ''}${repeat ? ' again' : ''}`;
    console.log(`${name} ${key} at ${code}${extra}`);
  };
  return (
    <View onKeyDown={log('outer down')} onKeyUp={log('outer up')}>
      <View focusable onKeyDown={log('down')} onKeyDownCapture={log('capture')} style={styles.button} />
    </View>
  );
}

function StyledTyping() {
  return (
    <TextInput multiline style={{padding: 0, fontSize: 20}}>
      <Text style={{fontSize: 40}}>big</Text> small
    </TextInput>
  );
}

function Typing() {
  const log = (name, describe) => ({nativeEvent}) => console.log(`${name} ${describe(nativeEvent)}`);
  return (
    <TextInput
      ref={input => (global.input = input)}
      autoFocus
      multiline
      maxLength={20}
      placeholder="Name"
      onContentSizeChange={log('size', ({contentSize: {width, height}}) => `${width} by ${height}`)}
      onEndEditing={log('ended with', ({text}) => text)}
      onKeyPress={log('key', ({key}) => key)}
      onScroll={log('scrolled to', ({contentOffset}) => contentOffset.y)}
      onSelectionChange={log('selected', ({selection}) => `${selection.start} to ${selection.end}`)}
      onSubmitEditing={log('submitted', ({text}) => text)}
      style={{padding: 5, fontSize: 20, color: '#0000ff'}}
    />
  );
}

function ViewsInText() {
  const [size, setSize] = useState(20);
  global.setSize = setSize;
  const box = <View style={{width: size, height: 30, backgroundColor: '#ff0000'}} />;
  return (
    <>
      <Text style={{padding: 5}}>
        {box}one
        <Text onPress={() => console.log('pressed')}>
          two
          <View style={{width: 40, height: 50, padding: 10, backgroundColor: '#ff0000'}}>
            <View style={{flex: 1, backgroundColor: '#0000ff'}} />
          </View>
        </Text>
      </Text>
      <Text numberOfLines={1}>
        {'one\ntwo'}
        {box}
      </Text>
    </>
  );
}

function Button({onPressIn}) {
  return (
    <Pressable
      hitSlop={{left: 1, top: 2, right: 3, bottom: 4}}
      onPressIn={onPressIn}
      onPress={event => console.log(`pressed at ${event.nativeEvent.locationX}`)}
      onPressOut={() => console.log('released')}
      style={({pressed}) => [styles.button, pressed && styles.pressed]}>
      <View pointerEvents="none" style={styles.extra} />
    </Pressable>
  );
}

// Pressing the button replaces it with another.
function Replaced() {
  const [key, setKey] = useState(0);
  return <Button key={key} onPressIn={() => setKey(1)} />;
}

// Uses what React Native has, to find what breaks.
function Everything() {
  useEffect(() => {
    for (const name of Object.keys(ReactNative)) {
      if (ReactNative[name] === undefined) {
        console.log(`missing: ${name}`);
      }
    }
    const {Alert, AppState, Clipboard, StatusBar, ToastAndroid, Vibration} = ReactNative;
    Alert.alert('Title', 'Message', [{text: 'OK'}]);
    AppState.addEventListener('change', () => {}).remove();
    Clipboard.setString('text é👋');
    StatusBar.setHidden(true);
    StatusBar.setBarStyle('auto');
    ToastAndroid.show('text', ToastAndroid.SHORT);
    Vibration.vibrate([1, 2], true);
    Vibration.cancel();
    input.current.focus();
    input.current.clear();
    console.log(`focused: ${input.current.isFocused()}, state: ${AppState.currentState}`);
    Clipboard.getString().then(text => console.log(`pasted ${text}`));
  }, []);
  const input = useRef(null);
  return (
    <>
      <ReactNative.ActivityIndicator />
      <ReactNative.Button title="Button" />
      <ReactNative.DrawerLayoutAndroid renderNavigationView={() => null} />
      <ReactNative.ImageBackground source={{uri: 'file:///a.png'}} />
      <ReactNative.InputAccessoryView />
      <ReactNative.KeyboardAvoidingView behavior="padding" />
      <ReactNative.Modal />
      <ReactNative.ProgressBarAndroid />
      <ScrollView refreshControl={<ReactNative.RefreshControl refreshing={false} />} />
      <ReactNative.SafeAreaView />
      <ReactNative.StatusBar hidden barStyle="auto" />
      <ReactNative.Switch />
      <ReactNative.TextInput ref={input} value="text" onChangeText={() => {}} style={styles.box} />
      <ReactNative.TouchableHighlight>
        <View />
      </ReactNative.TouchableHighlight>
      <ReactNative.TouchableNativeFeedback>
        <View />
      </ReactNative.TouchableNativeFeedback>
      <ReactNative.TouchableOpacity />
      <ReactNative.TouchableWithoutFeedback>
        <View />
      </ReactNative.TouchableWithoutFeedback>
      <View onLayout={() => setTimeout(() => console.log('used everything'), 50)} style={styles.box} />
    </>
  );
}

// Reports what it hears about the window and the desktop.
function System() {
  const colorScheme = useColorScheme();
  useEffect(() => console.log(`looks ${colorScheme}`), [colorScheme]);
  useEffect(() => {
    global.AccessibilityInfo = AccessibilityInfo;
    global.Appearance = Appearance;
    global.Linking = Linking;
    global.report = promise =>
      promise.then(
        () => console.log('resolved'),
        error => console.log(`rejected: ${error.message}`),
      );
    AppState.addEventListener('change', state =>
      console.log(`${state}, now ${AppState.currentState}`),
    );
    for (const event of ['screenReader', 'reduceMotion', 'darkerSystemColors']) {
      AccessibilityInfo.addEventListener(`${event}Changed`, isOn => console.log(`${event} ${isOn}`));
    }
    AppState.addEventListener('focus', () => console.log('focus'));
    AppState.addEventListener('blur', () => console.log('blur'));
    Appearance.addChangeListener(appearance => console.log(`changed to ${appearance.colorScheme}`));
    Linking.getInitialURL().then(url => console.log(`initial link: ${url}`));
  }, []);
  return null;
}

// All of them have a size of 10, times what the user wants.
function TextSizes() {
  const {fontScale} = useWindowDimensions();
  useEffect(() => console.log(`text is ${fontScale} times larger`), [fontScale]);
  return (
    <>
      <Text style={styles.sized}>One</Text>
      <Text style={styles.sized} allowFontScaling={false}>
        One
      </Text>
      <Text style={styles.sized} maxFontSizeMultiplier={1.5}>
        One
      </Text>
      <TextInput style={styles.sized} defaultValue="One" />
      <TextInput style={styles.sized} defaultValue="One" allowFontScaling={false} />
    </>
  );
}

// The first has no name, and the last changes in dark mode.
function ShowsComponents() {
  const isDark = useColorScheme() === 'dark';
  return (
    <>
      <Label />
      <Label name="first" color={PlatformColor('AccentColor')} />
      <Label name={isDark ? 'third' : 'second'} color={isDark ? undefined : '#00000001'} />
    </>
  );
}

function Unsupported() {
  return (
    <>
      <ReactNative.ProgressBarAndroid />
      <ReactNative.ProgressBarAndroid />
      <View onLayout={() => console.log('shown')} />
    </>
  );
}

// Reports where its content is whenever that changes. The first time it's
// dragged, it scrolls to the end.
function Scrolling() {
  const content = useRef(null);
  const scrollView = useRef(null);
  useEffect(() => {
    let last;
    const timer = setInterval(() => {
      const {top} = content.current.getBoundingClientRect();
      if (top !== last) {
        console.log(`at ${top}`);
      }
      last = top;
    }, 5);
    return () => clearInterval(timer);
  }, []);
  return (
    <ScrollView
      ref={scrollView}
      contentOffset={{x: 0, y: 20}}
      decelerationRate="fast"
      disableIntervalMomentum
      snapToEnd={false}
      snapToOffsets={[50, 120]}
      indicatorStyle="white"
      persistentScrollbar
      showsHorizontalScrollIndicator={false}
      onScroll={({nativeEvent: {contentOffset, contentSize, layoutMeasurement}}) =>
        console.log(`scrolled ${contentOffset.y}, ${layoutMeasurement.height}/${contentSize.height}`)
      }
      onScrollBeginDrag={() => scrollView.current.scrollTo({y: 30, animated: false})}
      onMomentumScrollBegin={event =>
        console.log(`goes on at ${event.nativeEvent.contentOffset.y}`)
      }
      onMomentumScrollEnd={event =>
        console.log(`stopped at ${event.nativeEvent.contentOffset.y}`)
      }
      onScrollEndDrag={({nativeEvent: {contentOffset, targetContentOffset, velocity}}) => {
        console.log(`let go at ${contentOffset.y} by ${velocity.y} to ${targetContentOffset.y}`);
        scrollView.current.scrollToEnd();
        scrollView.current.flashScrollIndicators();
      }}
      style={styles.scrolling}>
      <View ref={content} style={{height: 300}} />
    </ScrollView>
  );
}

function Images() {
  const sources = [
    {
      uri: 'file:///small.png',
      width: 10,
      height: 10,
      method: 'POST',
      headers: {b: '2', c: '3', a: '1'},
      body: 'body',
      cache: 'force-cache',
    },
    {uri: 'file:///large.png', width: 50, height: 50, scale: 2},
  ];
  return (
    <>
      <Image source={sources} style={styles.image} />
      <Image source={sources[0]} resizeMode="contain" style={styles.image} />
      <Image
        defaultSource={sources[1]}
        blurRadius={4}
        tintColor="#12345678"
        style={styles.image}
      />
    </>
  );
}

function Picture() {
  const {uri, width, height} = resolveAssetSource(require('./images/square.png'));
  useEffect(() => console.log(`${uri} ${width}x${height}`), [uri, width, height]);
  return null;
}

const styles = StyleSheet.create({
  sized: {fontSize: 10, lineHeight: 20, letterSpacing: 1, padding: 0},
  image: {width: 100, height: 100, borderWidth: 1, padding: 2},
  scrolling: {flexGrow: 0, width: 100, height: 100, borderWidth: 5},
  container: {flex: 1, padding: 10, backgroundColor: 'white'},
  box: {
    width: '50%',
    height: 40,
    backgroundColor: '#1f6feb',
    borderRadius: 8,
    borderTopLeftRadius: 4,
    opacity: 0.5,
    borderWidth: 2.4,
    borderTopWidth: 0.1,
    borderRightColor: 'red',
    outlineWidth: 1,
    outlineStyle: 'dotted',
    overflow: 'hidden',
    transform: [{translateX: '10%'}, {scale: 2}],
    transformOrigin: 'left top',
  },
  text: {fontSize: 20, color: 'black'},
  count: {fontSize: 24, color: 'red'},
  label: {alignSelf: 'flex-start', textAlign: 'center', padding: 5},
  extra: {height: 5, backgroundColor: 'blue'},
  button: {padding: 10, backgroundColor: 'white'},
  pressed: {backgroundColor: 'red'},
  narrow: {height: 6, backgroundColor: 'green'},
});

AppRegistry.registerComponent('App', () => App);
AppRegistry.registerComponent('Button', () => Button);
AppRegistry.registerComponent('CutText', () => CutText);

// Takes a few milliseconds to lay out.
function ManyViews() {
  const [color, setColor] = useState('red');
  global.setColor = setColor;
  return (
    <>
      <View style={{height: 10, backgroundColor: color}} />
      <View>{manyViews}</View>
    </>
  );
}

const manyViews = Array.from({length: 3000}, (_, index) => (
  <View key={index} style={{height: 1, marginRight: '10%'}} />
));

AppRegistry.registerComponent('ManyViews', () => ManyViews);

// Says what its modal hears and how large it is, and closes it when it's asked to.
function Modals() {
  const [isOpen, setIsOpen] = useState(true);
  return (
    <View style={{padding: 10}}>
      <ReactNative.Modal
        animationType="slide"
        visible={isOpen}
        onShow={() => console.log('shown')}
        onRequestClose={() => setIsOpen(false)}>
        <View
          onLayout={({nativeEvent: {layout}}) => console.log(`${layout.width}x${layout.height}`)}
          style={{flex: 1}}
        />
      </ReactNative.Modal>
    </View>
  );
}

// Always the same numbers, from 0 to `max`.
function makeRandom() {
  let state = 1;
  return max => {
    state = (state * 48271) % 2147483647;
    return state % max;
  };
}

// Adds, removes, moves and resizes views all the time. Views without a color are left out
// by React Native, so what's in them moves to another view when that changes.
function Changes({isAnimated}) {
  const [groups, setGroups] = useState([]);
  useEffect(() => {
    const random = makeRandom();
    const makeBoxes = depth =>
      Array.from({length: 8}, (_, key) => ({key, order: random(100)}))
        .filter(() => random(3) > 0)
        .sort((one, other) => one.order - other.order)
        .map(({key}) => ({
          key,
          width: 10 + random(50),
          hasColor: random(4) > 0,
          boxes: depth > 0 && random(2) > 0 ? makeBoxes(depth - 1) : [],
        }));
    const change = left => {
      if (left === 0) {
        setTimeout(() => console.log('settled'), 200);
        return;
      }
      const type = ['linear', 'easeInEaseOut', 'spring'][random(3)];
      const property = ['opacity', 'scaleXY'][random(2)];
      const duration = 10 + random(60);
      const wait = random(30);
      const isConfigured = random(5) > 0;
      if (isAnimated && isConfigured) {
        const fade = {type: 'linear', property};
        const update = {type, springDamping: 0.5};
        LayoutAnimation.configureNext({duration, create: fade, update, delete: fade});
      }
      setGroups(makeBoxes(2));
      setTimeout(() => change(left - 1), isAnimated ? wait : 0);
    };
    change(100);
  }, [isAnimated]);
  const show = ({key, width, hasColor, boxes}) => (
    <View key={key} style={{minWidth: width, minHeight: 5, backgroundColor: hasColor ? 'red' : undefined}}>
      {boxes.map(show)}
    </View>
  );
  return groups.map(show);
}

function CallsModule() {
  useEffect(() => {
    const Test = ReactNative.TurboModuleRegistry.getEnforcing('Test');
    const person = {
      firstName: 'Zoé 👋',
      age: 30,
      friends: [{firstName: '', friends: [], notes: {}}],
      notes: {a: 0.5, b: -2},
      unknown: true,
    };
    const loop = {};
    loop.loop = loop;
    const attempt = call => {
      try {
        console.log(JSON.stringify(call()));
      } catch (error) {
        console.log(String(error));
      }
    };
    const run = async () => {
      const names = [];
      for (const name in Test) {
        names.push(name);
      }
      console.log(names.join());
      attempt(() => Test.birthday(person));
      attempt(() => Test.fail());
      attempt(() => Test.birthday({}));
      attempt(() => Test.birthday(() => {}));
      attempt(() => Test.birthday(loop));
      const show = promise => promise.then(console.log, error => console.log(String(error)));
      await Promise.all([show(Test.wait(300, 'slow')), show(Test.wait(0, 'fast'))]);
      await show(Test.wait());
      await show(Test.panic('oh no'));
      console.log('done');
    };
    run().catch(console.error);
  }, []);
  return null;
}

function PassesBytes() {
  useEffect(() => {
    const Test = ReactNative.TurboModuleRegistry.getEnforcing('Test');
    const reverse = data => {
      try {
        const reversed = Test.reverse(data);
        console.log(`${reversed instanceof ArrayBuffer} ${new Uint8Array(reversed).join()}`);
      } catch (error) {
        console.log(String(error));
      }
    };
    const data = new Uint8Array([1, 2, 3]);
    reverse(data.buffer);
    reverse(new ArrayBuffer(0));
    reverse(new Uint16Array([1, 2, 3, 4]).subarray(2));
    console.log(data.join());
    reverse();
    console.log('done');
  }, []);
  return null;
}

function ListensToModule() {
  useEffect(() => {
    const Test = ReactNative.TurboModuleRegistry.getEnforcing('Test');
    const run = async () => {
      const heard = [[], []];
      const [first, second] = heard.map(numbers =>
        Test.onNumber(number => numbers.push(number)),
      );
      await Test.count(3);
      first.remove();
      await Test.count(2);
      second.remove();
      await Test.count(1);
      console.log(JSON.stringify(heard));
    };
    run().catch(console.error);
  }, []);
  return null;
}

function HearsNumber() {
  useEffect(() => {
    let hasHeard = false;
    ReactNative.TurboModuleRegistry.getEnforcing('Test').onNumber(() => {
      if (!hasHeard) {
        console.log('heard');
      }
      hasHeard = true;
    });
  }, []);
  return null;
}

AppRegistry.registerComponent('PassesBytes', () => PassesBytes);
AppRegistry.registerComponent('ListensToModule', () => ListensToModule);
AppRegistry.registerComponent('HearsNumber', () => HearsNumber);

function KeepsModuleBusy() {
  useEffect(() => {
    const Test = ReactNative.TurboModuleRegistry.getEnforcing('Test');
    Test.wait(200, '').then(console.log);
    Test.panic('').catch(console.log);
    Test.wait(300, '').catch(console.log);
    console.log('started');
  }, []);
  return null;
}

// Functions of modules don't keep them, so something else has to.
function FindsModulesAgain() {
  useEffect(() => {
    const {get} = ReactNative.TurboModuleRegistry;
    for (const name of ['Appearance', 'PlatformConstants', 'Test']) {
      console.log(`${name} ${get(name) === get(name)}`);
    }
    console.log(`Missing ${get('Missing')}`);
  }, []);
  return null;
}

AppRegistry.registerComponent('FindsModulesAgain', () => FindsModulesAgain);
AppRegistry.registerComponent('KeepsModuleBusy', () => KeepsModuleBusy);
AppRegistry.registerComponent('CallsModule', () => CallsModule);
AppRegistry.registerComponent('Modals', () => Modals);
AppRegistry.registerComponent('Changes', () => Changes);
AppRegistry.registerComponent('AnimatedChanges', () => () => <Changes isAnimated />);
AppRegistry.registerComponent('Everything', () => Everything);
AppRegistry.registerComponent('Fingers', () => Fingers);
AppRegistry.registerComponent('Keys', () => Keys);
AppRegistry.registerComponent('Hovered', () => Hovered);
AppRegistry.registerComponent('Images', () => Images);
AppRegistry.registerComponent('NestedText', () => NestedText);
AppRegistry.registerComponent('Picture', () => Picture);
AppRegistry.registerComponent('Replaced', () => Replaced);
AppRegistry.registerComponent('Scrolling', () => Scrolling);
AppRegistry.registerComponent('StyledText', () => StyledText);
AppRegistry.registerComponent('System', () => System);
AppRegistry.registerComponent('TextLayouts', () => TextLayouts);
AppRegistry.registerComponent('StyledTyping', () => StyledTyping);
AppRegistry.registerComponent('Typing', () => Typing);
AppRegistry.registerComponent('ShowsComponents', () => ShowsComponents);
AppRegistry.registerComponent('Unsupported', () => Unsupported);
AppRegistry.registerComponent('ViewsInText', () => ViewsInText);
AppRegistry.registerComponent('Broken', () => () => {
  throw new Error('broken component');
});
AppRegistry.registerComponent('TextSizes', () => TextSizes);
