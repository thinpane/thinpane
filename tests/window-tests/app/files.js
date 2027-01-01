import {useEffect, useState} from 'react';
import {AppRegistry, View} from 'react-native';
import {Directory, File, FileMode, Paths} from '@thinpane/file-system';

function assertEqual(actual, expected) {
  const [one, other] = [actual, expected].map(value => JSON.stringify(value));
  if (one !== other) {
    throw new Error(`${one} isn't ${other}`);
  }
}

function assertThrows(run) {
  let result;
  try {
    result = run();
  } catch {
    return;
  }
  throw new Error(`${run} returned ${result}`);
}

async function useFiles() {
  const folder = new Directory(Paths.document, 'some notes');
  assertEqual(folder.exists, false);
  folder.create();
  assertThrows(() => folder.create());

  const file = folder.createFile('é #1.txt', 'text/plain');
  assertEqual(file.uri, `${Paths.document.uri}some%20notes/%C3%A9%20%231.txt`);
  assertEqual([file.name, file.extension, file.type], ['é #1.txt', '.txt', 'text/plain']);
  assertEqual(file.parentDirectory.uri, folder.uri);
  assertEqual(file.path, `${folder.path}/é #1.txt`);
  assertEqual([folder.path, Paths.document.path].map(path => `file://${path}/`), [
    decodeURI(folder.uri),
    Paths.document.uri,
  ]);
  await file.write('{"a":');
  file.writeSync('1}', {append: true});
  assertEqual([await file.json(), file.textSync()], [{a: 1}, '{"a":1}']);
  assertEqual([file.size, file.info().size, file.info().uri], [7, 7, file.uri]);
  assertEqual(Math.abs(file.lastModified - Date.now()) < 60000, true);
  assertEqual(await file.digest('MD5'), 'bb6cb5c68df4652941caf652a366f2d8');

  // Only a part of a buffer.
  const bytes = new Uint8Array([0, 1, 2, 255]).subarray(1);
  await file.write(bytes);
  assertEqual([...(await file.bytes())], [1, 2, 255]);
  assertEqual([...new Uint8Array(await file.arrayBuffer())], [1, 2, 255]);
  file.writeSync(file.base64Sync() + '', {encoding: 'base64'});
  assertEqual([...file.bytesSync()], [1, 2, 255]);

  const handle = file.open();
  assertEqual([...(await handle.readBytes(2))], [1, 2]);
  handle.offset = 1;
  handle.writeBytesSync(bytes);
  assertEqual([handle.offset, handle.size], [4, 4]);
  handle.close();
  assertEqual([handle.offset, handle.size], [null, null]);
  assertThrows(() => handle.readBytesSync(1));
  assertThrows(() => file.open(FileMode.ReadOnly).writeBytesSync(bytes));

  const copy = new File(folder, 'copy');
  await file.copy(copy);
  assertEqual([copy.exists, copy.size, copy.type], [true, 4, '']);
  file.rename('b.png');
  assertEqual([file.name, file.exists], ['b.png', true]);
  assertEqual(file.path, `${folder.path}/b.png`);
  const inner = folder.createDirectory('inner');
  await file.move(inner);
  assertEqual(Paths.relative(folder, file), 'inner/b.png');
  const listed = folder.list().sort((one, other) => (one.name < other.name ? -1 : 1));
  assertEqual(
    listed.map(entry => [entry.name, entry instanceof Directory]),
    [
      ['copy', false],
      ['inner', true],
    ],
  );
  assertEqual([folder.size, folder.info().files.length], [8, 2]);
  assertEqual(Paths.info(folder.uri, 'inner'), {exists: true, isDirectory: true});
  assertEqual(Paths.info(folder.uri, 'x'), {exists: false, isDirectory: null});

  const reason = await new File(folder, 'x').text().catch(error => error.message);
  assertEqual(reason.includes('some notes/x'), true);
  assertEqual(new File(folder, 'x').lastModified, null);
  copy.delete();
  inner.delete();
  assertEqual(folder.list(), []);

  assertEqual(Paths.cache.exists && Paths.bundle.exists, true);
  assertEqual(Paths.join(Paths.cache, 'a', '..', 'b'), `${Paths.cache.uri}b`);
  assertEqual(Paths.availableDiskSpace <= Paths.totalDiskSpace, true);
  await new File(Paths.cache, 'done').write('done');
}

// What a test's desktop answers, one after the other.
async function pickFiles() {
  const one = await File.pickFileAsync();
  assertEqual([one.canceled, one.result instanceof File], [false, true]);
  assertEqual([one.result.name, one.result.path], ['a b.png', '/home/a b.png']);
  const several = await File.pickFileAsync({
    multipleFiles: true,
    mimeTypes: ['image/*', 'application/pdf'],
    initialUri: Paths.document.uri,
  });
  assertEqual(
    several.result.map(file => file.uri),
    ['file:///a', 'file:///b'],
  );
  assertEqual(await File.pickFileAsync({mimeTypes: '*/*'}), {result: null, canceled: true});
  const folder = await Directory.pickDirectoryAsync();
  assertEqual([folder.uri, folder instanceof Directory], ['file:///c%20d/', true]);
  assertEqual(folder.path, '/c d');
  const canceled = await Directory.pickDirectoryAsync().catch(error => error.code);
  assertEqual(canceled, 'ERR_PICKER_CANCELLED');
  const failed = await Directory.pickDirectoryAsync().catch(error => error);
  assertEqual([failed.message.includes('no dialogs today'), failed.code], [true, undefined]);
  const reason = await File.pickFileAsync().catch(error => error.message);
  assertEqual(reason.includes('no dialogs today'), true);
}

// Green once all works, and red if not.
function Check({run}) {
  const [backgroundColor, setColor] = useState('#0000ff');
  useEffect(() => {
    run().then(
      () => setColor('#00ff00'),
      error => {
        console.warn(error.message);
        setColor('#ff0000');
      },
    );
  }, [run]);
  return <View style={{flex: 1, backgroundColor}} />;
}

AppRegistry.registerComponent('Files', () => () => <Check run={useFiles} />);
AppRegistry.registerComponent('PickedFiles', () => () => <Check run={pickFiles} />);
