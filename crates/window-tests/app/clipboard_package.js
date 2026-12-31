import {useState} from 'react';
import {AppRegistry, Button, Text, View} from 'react-native';
import * as Clipboard from '@thinpane/clipboard';

const HTML = {preferredFormat: Clipboard.StringFormat.HTML};

// Red, with 2 by 1 pixels.
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGP4z8Dwn4EBAAj+Af9IxWaQAAAAAElFTkSuQmCC';

const describe = image =>
  image && `${image.data.split(',')[0]} ${image.size.width}x${image.size.height}`;

const ACTIONS = {
  Has: () => Clipboard.hasStringAsync(),
  Get: () => Clipboard.getStringAsync(),
  'Get HTML': () => Clipboard.getStringAsync(HTML),
  Set: () => {
    // The last one stays.
    Clipboard.setStringAsync('old');
    return Clipboard.setStringAsync('é👋');
  },
  'Set HTML': () =>
    Clipboard.setStringAsync('<p>é <b>a</b></p>', {inputFormat: Clipboard.StringFormat.HTML}),
  'Set and get': () => {
    Clipboard.setStringAsync('now');
    return Clipboard.getStringAsync();
  },
  'Has image': () => Clipboard.hasImageAsync(),
  'Get PNG': async () => describe(await Clipboard.getImageAsync({format: 'png'})),
  'Get JPEG': async () =>
    describe(await Clipboard.getImageAsync({format: 'jpeg', jpegQuality: 0.5})),
  'Set image': () => Clipboard.setImageAsync(PNG),
  'Same image': async () => {
    const {data} = await Clipboard.getImageAsync({format: 'png'});
    return data === `data:image/png;base64,${PNG}`;
  },
  'Bad image': () => Clipboard.setImageAsync('?'),
  'Has files': () => Clipboard.hasFilesAsync(),
  'Get files': () => Clipboard.getFilesAsync(),
  'Set files': () => Clipboard.setFilesAsync(['file:///a/b%20c.txt', 'file:///d/']),
  'Bad files': () => Clipboard.setFilesAsync(['https://example.org/']),
};

function Copying() {
  const [results, setResults] = useState([]);
  const run = async name => {
    let result;
    try {
      result = JSON.stringify(await ACTIONS[name]()) ?? 'done';
    } catch (error) {
      result = `${error.code} ${error.message}`;
    }
    setResults(old => [...old, `${name}: ${result}`]);
  };
  return (
    <View>
      {Object.keys(ACTIONS).map(name => (
        <Button key={name} title={name} onPress={() => run(name)} />
      ))}
      {results.map((result, index) => (
        <Text key={index}>{`${index + 1}. ${result}`}</Text>
      ))}
    </View>
  );
}

AppRegistry.registerComponent('Copying', () => Copying);
