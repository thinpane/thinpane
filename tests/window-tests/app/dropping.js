import {useState} from 'react';
import {AppRegistry, Modal, Pressable, ScrollView, Text, TextInput, View} from 'react-native';
import {Window} from 'thinpane';

// Says what each view hears of files that are dragged over it.
function Dropping() {
  const [heard, setHeard] = useState([]);
  const [isGone, setIsGone] = useState(false);
  const [shown, setShown] = useState();
  const hear = what => setHeard(old => [...old, `${old.length + 1}. ${what}`]);
  const target = name => {
    const hearOf = what => ({nativeEvent: {dataTransfer}}) =>
      hear(`${name} ${what} [${dataTransfer.types}] ${dataTransfer.files.length}`);
    return {
      onDragEnter: hearOf('entered'),
      onDragLeave: hearOf('left'),
      onDrop: async ({nativeEvent: {clientX, clientY, pageX, pageY, dataTransfer}}) => {
        const files = await Promise.all(
          dataTransfer.files.map(async file => {
            const isFile = file instanceof File && file.lastModified > 0;
            const form = new FormData();
            form.append('file', file);
            const [{uri}] = form.getParts();
            const isOnDisk = uri === file.uri && uri.endsWith('/a%20note.txt') &&
              uri === encodeURI(`file://${file.path}`);
            const content = await file.text();
            return `${isFile} ${file.name} ${file.type} ${file.size} ${content} ${isOnDisk}`;
          }),
        );
        const folders = dataTransfer.directories.map(({name, uri, path}) => `${name} ${uri} ${path}`);
        const isSame = clientX === pageX && clientY === pageY;
        hear(`${name} got ${[...folders, ...files].join(', ')} at ${pageX} ${pageY} ${isSame}`);
      },
    };
  };
  // What's behind a modal can't be found.
  const lines = heard.map(line => <Text key={line}>{line}</Text>);
  return (
    <>
      <View {...target('outer')} style={{height: 120}}>
        <View {...target('inner')} style={{margin: 20, width: 100, height: 60}}>
          <Text>In it</Text>
        </View>
        <TextInput
          defaultValue="Field"
          style={{position: 'absolute', left: 200, top: 20, width: 100, height: 40}}
        />
        <Modal transparent visible={shown === 'modal'}>
          <View {...target('modal')} style={{width: 100, height: 60}} />
          <View style={{marginTop: 100}}>{lines}</View>
        </Modal>
      </View>
      <View style={{height: 40}} onDragEnter={() => hear('wrong')} />
      <ScrollView {...target('list')} contentOffset={{x: 0, y: 80}} style={{maxHeight: 80}}>
        <View {...target('first')} style={{height: 80}} />
        <View {...target('second')} style={{width: 100, height: 80}} />
      </ScrollView>
      <View style={{height: 40}}>
        {!isGone && (
          <View {...target('gone')} onDragEnter={() => setIsGone(true)} style={{flex: 1}}>
            <Text>Still here</Text>
          </View>
        )}
      </View>
      {['modal', 'window'].map(name => (
        <Pressable key={name} onPress={() => setShown(name)}>
          <Text>Open {name}</Text>
        </Pressable>
      ))}
      {shown === 'window' && (
        <Window width={200} height={100}>
          <View {...target('window')} style={{flex: 1}} />
        </Window>
      )}
      {shown !== 'modal' && lines}
    </>
  );
}

AppRegistry.registerComponent('Dropping', () => Dropping);
