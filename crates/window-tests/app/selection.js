import {useState} from 'react';
import {
  AppRegistry,
  PanResponder,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import {SelectionArea} from 'thinpane';

// Text that scrolls, with a link that turns the bar under it green, and a field.
function SelectableText() {
  const [color, setColor] = useState('#ff0000');
  return (
    <>
      <ScrollView style={{height: 100, flexGrow: 0}}>
        <Text selectable style={{fontSize: 20, lineHeight: 25, padding: 5}}>
          one <Text style={{backgroundColor: '#ffff00'}}>two</Text>{' '}
          <View style={{width: 10, height: 10, backgroundColor: '#0000ff'}} /> three{'\n'}
          <Text onPress={() => setColor('#00ff00')}>link to press</Text>
          {'\nfour\nfive\nsix\nseven\neight\nnine\nten'}
        </Text>
      </ScrollView>
      <View style={{height: 50, backgroundColor: color}} />
      <Text style={{height: 25}}>fixed</Text>
      <TextInput defaultValue="field" style={{height: 25, padding: 0}} />
    </>
  );
}

AppRegistry.registerComponent('SelectableText', () => SelectableText);

const LINES = ['first line', '', 'third line'];

// Lines with their numbers, in another order than they show. Under them are two texts side by
// side, then a button and something to drag, then the last text of the area. All of it is in
// rows that are 25 tall.
function SelectionAreas() {
  const [pressed, setPressed] = useState(false);
  const [handle, setHandle] = useState('#ff0000');
  const [responder] = useState(() =>
    PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onPanResponderGrant: () => setHandle('#0000ff'),
      onPanResponderRelease: () => setHandle('#00ff00'),
    }),
  );
  return (
    <>
      <SelectionArea style={{height: 175}}>
        {[2, 0, 1].map(index => (
          <View key={index} style={[styles.line, {top: index * 25}]}>
            <Text style={[styles.text, {width: 30}]}>{index + 1}</Text>
            <Text selectable style={[styles.text, {flex: 1}]}>
              {LINES[index]}
            </Text>
          </View>
        ))}
        <View style={{flexDirection: 'row', marginTop: 75}}>
          <Text selectable style={[styles.text, {width: 100}]}>
            left
          </Text>
          <Text selectable style={styles.text}>
            right
          </Text>
        </View>
        <View style={{flexDirection: 'row', height: 25}}>
          <Pressable
            onPress={() => setPressed(true)}
            style={{width: 100, backgroundColor: pressed ? '#00ff00' : '#ff0000'}}
          />
          <View {...responder.panHandlers} style={{width: 100, backgroundColor: handle}} />
        </View>
        <Text selectable style={styles.text}>
          last words
        </Text>
      </SelectionArea>
      <Text selectable style={styles.text}>
        outside
      </Text>
      <Text selectable style={styles.text}>
        below
      </Text>
    </>
  );
}

const styles = StyleSheet.create({
  line: {position: 'absolute', left: 0, right: 0, height: 25, flexDirection: 'row'},
  text: {fontSize: 20, lineHeight: 25},
});

AppRegistry.registerComponent('SelectionAreas', () => SelectionAreas);
