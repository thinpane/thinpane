import {AppRegistry, View} from 'react-native';
import {
  SafeAreaProvider,
  SafeAreaView,
  useSafeAreaFrame,
  useSafeAreaInsets,
} from 'react-native-safe-area-context';

// Next to something 50 wide, a view that's as wide as half of the rest. It would be moved by
// anything that covers the window's edges.
function SafeArea() {
  return (
    <View style={{flex: 1, flexDirection: 'row', backgroundColor: '#ffff00'}}>
      <View style={{width: 50}} />
      <SafeAreaProvider>
        <SafeAreaView style={{flex: 1}}>
          <Half />
        </SafeAreaView>
      </SafeAreaProvider>
    </View>
  );
}

function Half() {
  const {x, width, height} = useSafeAreaFrame();
  const {top, left} = useSafeAreaInsets();
  return (
    <View
      style={{
        marginTop: top,
        marginLeft: left,
        width: width / 2,
        height,
        backgroundColor: x === 50 ? '#0000ff' : '#ff0000',
      }}
    />
  );
}

AppRegistry.registerComponent('SafeArea', () => SafeArea);
