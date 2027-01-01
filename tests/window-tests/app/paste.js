import {useState} from 'react';
import {AppRegistry, Image, Text, TextInput} from 'react-native';

const read = file =>
  new Promise(resolve => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => resolve('nothing');
    reader.readAsText(file);
  });

// Says what each field gets, and shows the last file as an image.
function Pasting() {
  const [heard, setHeard] = useState([]);
  const [image, setImage] = useState();
  const hear = what => setHeard(old => [...old, `${old.length + 1}. ${what}`]);
  const onPaste = async ({nativeEvent: {clipboardData}}) => {
    const {directories, files, types} = clipboardData;
    hear(`pasted ${JSON.stringify(clipboardData.getData('text/plain'))} [${types}]`);
    for (const {name, uri, path} of directories) {
      hear(`folder ${name} ${uri} ${path}`);
    }
    for (const file of files) {
      const isFile = file instanceof File && file.lastModified > 0;
      const content = file.type === 'text/plain' ? await read(file) : `${file.size} bytes`;
      const isSame = file.uri && decodeURI(file.uri) === `file://${file.path}`;
      const place = isSame ? file.path.split('/').at(-1) : `nowhere ${file.path}`;
      hear(`${isFile} ${file.name} ${file.type} ${place}: ${content}`);
    }
    if (files.length > 0) {
      setImage(URL.createObjectURL(files.at(-1)));
    }
  };
  const field = {
    onChangeText: text => hear(`changed ${JSON.stringify(text)}`),
    style: {height: 40, padding: 0},
  };
  return (
    <>
      <TextInput
        {...field}
        aria-label="Files"
        acceptPasteTypes={['image/*', 'text/plain']}
        onPaste={onPaste}
      />
      <TextInput {...field} aria-label="Text" onPaste={onPaste} />
      <TextInput
        {...field}
        aria-label="All"
        acceptPasteTypes={['*/*']}
        onPaste={onPaste}
        style={{position: 'absolute', left: 200, top: 120, width: 100, height: 40, padding: 0}}
      />
      <TextInput
        {...field}
        aria-label="Folders"
        acceptPasteTypes={['image/*', 'inode/directory']}
        onPaste={onPaste}
        style={{position: 'absolute', left: 300, top: 120, width: 100, height: 40, padding: 0}}
      />
      <TextInput {...field} aria-label="Plain" acceptPasteTypes={['image/*']} />
      <Image
        source={image && {uri: image}}
        resizeMode="stretch"
        style={{width: 40, height: 40}}
      />
      {heard.map(line => (
        <Text key={line}>{line}</Text>
      ))}
    </>
  );
}

AppRegistry.registerComponent('Pasting', () => Pasting);
