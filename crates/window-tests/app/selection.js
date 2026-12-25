import {useState} from 'react';
import {AppRegistry, ScrollView, Text, TextInput, View} from 'react-native';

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
