import {createContext, useContext, useEffect, useState} from 'react';
import {
  Alert,
  Animated,
  AppRegistry,
  Modal,
  Pressable,
  ScrollView,
  TextInput,
  useWindowDimensions,
  View,
} from 'react-native';
import {useCloseRequest, useShortcut, useWindow, useWindowTitle, Window} from 'thinpane';

import {FocusedButton} from './input';

const Count = createContext(null);

// As long as the count that all windows share.
function Bar() {
  const {count} = useContext(Count);
  return <View style={{width: count * 20, height: 20, backgroundColor: '#0000ff'}} />;
}

// The button opens and closes another window, and is green while that's open. Ctrl+K counts.
function Windows() {
  const [count, setCount] = useState(0);
  const [isOpen, setIsOpen] = useState(false);
  useShortcut('Ctrl+K', () => setCount(count + 1));
  return (
    <Count.Provider value={{count, setCount}}>
      <View style={{flex: 1, backgroundColor: '#ffffff'}}>
        <Bar />
        <Pressable
          onPress={() => setIsOpen(!isOpen)}
          style={{flex: 1, backgroundColor: isOpen ? '#00ff00' : '#ff0000'}}>
          {isOpen && (
            <Window
              title={`Count ${count}`}
              width={300}
              height={200}
              minWidth={150}
              minHeight={120}
              onRequestClose={() => setIsOpen(false)}>
              <Tools />
            </Window>
          )}
        </Pressable>
      </View>
    </Count.Provider>
  );
}

// Below the bar, a button that counts, one that shows whether it has the focus, and one that
// opens a modal. Then a field that counts its letters, and something to scroll. Ctrl+K counts
// by five, F11 makes the window full screen and Escape closes it.
function Tools() {
  const {count, setCount} = useContext(Count);
  const [isOpen, setIsOpen] = useState(false);
  const {isFullScreen, setFullScreen, close} = useWindow();
  useShortcut('Ctrl+K', () => setCount(count + 5));
  useShortcut('F11', () => setFullScreen(!isFullScreen));
  useShortcut('Escape', close);
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <Bar />
      <View style={{flexDirection: 'row'}}>
        <Pressable
          onPress={() => setCount(count + 1)}
          style={{width: 100, height: 50, backgroundColor: '#ffff00'}}
        />
        <FocusedButton />
        <Pressable
          onPress={() => setIsOpen(true)}
          style={{width: 100, height: 50, backgroundColor: '#00ffff'}}
        />
      </View>
      <TextInput
        onChangeText={text => setCount(text.length)}
        style={{height: 30, padding: 0, backgroundColor: '#dddddd'}}
      />
      <ScrollView>
        <View style={{height: 100, backgroundColor: '#ff0000'}} />
        <View style={{height: 400, backgroundColor: '#00ff00'}} />
      </ScrollView>
      <Modal visible={isOpen} backdropColor="#ff00ff" onRequestClose={() => setIsOpen(false)} />
    </View>
  );
}

// The other window is open from the start. The first time that the user closes it, it only
// gets another title. Its square moves to the right with an animation
// or with JavaScript.
function Guarded({usesJavaScript}) {
  const [isOpen, setIsOpen] = useState(true);
  return (
    <View style={{flex: 1, backgroundColor: isOpen ? '#0000ff' : '#ff0000'}}>
      {isOpen && (
        <Window width={200} height={100} onRequestClose={() => setIsOpen(false)}>
          <Guard />
          {usesJavaScript ? <Stepping /> : <Moving />}
        </Window>
      )}
    </View>
  );
}

function Guard() {
  const [wasAsked, setWasAsked] = useState(false);
  useCloseRequest(wasAsked ? null : () => setWasAsked(true));
  useWindowTitle(wasAsked ? 'Really?' : null);
  return null;
}

function Moving() {
  const [position] = useState(() => new Animated.Value(0));
  useEffect(() => {
    Animated.timing(position, {toValue: 150, duration: 1000, useNativeDriver: true}).start();
  }, []);
  return <Animated.View style={[square, {transform: [{translateX: position}]}]} />;
}

function Stepping() {
  const [step, setStep] = useState(0);
  useEffect(() => {
    if (step < 30) {
      requestAnimationFrame(() => setStep(step + 1));
    }
  }, [step]);
  return <View style={[square, {left: step * 5}]} />;
}

// Half as wide as the window.
function Half() {
  const {width} = useWindowDimensions();
  return <View style={{width: width / 2, flex: 1, backgroundColor: '#0000ff'}} />;
}

function FullScreenHalf() {
  const {isFullScreen, setFullScreen} = useWindow();
  useShortcut('F11', () => setFullScreen(!isFullScreen));
  return <Half />;
}

function Halves() {
  return (
    <>
      <Half />
      <Window width={300} height={200}>
        <FullScreenHalf />
      </Window>
    </>
  );
}

// The left half of both windows shows an alert, which makes them green when it's closed. The
// right half of the other window closes it and shows one.
function AlertingWindows() {
  const [isOpen, setIsOpen] = useState(true);
  const [isRead, setIsRead] = useState(false);
  const alert = () => Alert.alert('Saved', null, [{onPress: () => setIsRead(true)}]);
  const buttonStyle = {flex: 1, backgroundColor: isRead ? '#00ff00' : '#ffffff'};
  const closeAndAlert = () => {
    setIsOpen(false);
    alert();
  };
  return (
    <>
      <Pressable onPress={alert} style={buttonStyle} />
      {isOpen && (
        <Window width={400} height={300}>
          <View style={{flex: 1, flexDirection: 'row'}}>
            <Pressable onPress={alert} style={buttonStyle} />
            <Pressable onPress={closeAndAlert} style={buttonStyle} />
          </View>
        </Window>
      )}
    </>
  );
}

// Changes all the time, next to another window that only does at first, and out of view.
function Redrawing() {
  const [step, setStep] = useState(0);
  useEffect(() => {
    const id = requestAnimationFrame(() => setStep(step + 1));
    return () => cancelAnimationFrame(id);
  }, [step]);
  return (
    <>
      <View style={{width: step % 100, height: 50, backgroundColor: '#ff0000'}} />
      <Window width={200} height={100}>
        <View style={square} />
        <View style={{width: Math.min(step, 30), height: 50, marginTop: 1000}} />
      </Window>
    </>
  );
}

const square = {width: 50, height: 50, backgroundColor: '#ff0000'};

AppRegistry.registerComponent('Windows', () => Windows);
AppRegistry.registerComponent('Animated window', () => Guarded);
AppRegistry.registerComponent('Stepping window', () => () => <Guarded usesJavaScript />);
AppRegistry.registerComponent('Halves', () => Halves);
AppRegistry.registerComponent('Alerting windows', () => AlertingWindows);
AppRegistry.registerComponent('Busy window with another', () => Redrawing);
