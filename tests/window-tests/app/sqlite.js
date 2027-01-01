import {Component, useEffect, useState} from 'react';
import {AppRegistry, Button, Text, View} from 'react-native';
import {Paths} from '@thinpane/file-system';
import {
  defaultDatabaseDirectory,
  deleteDatabaseAsync,
  deleteDatabaseSync,
  openDatabaseAsync,
  openDatabaseSync,
  SQLiteProvider,
  useSQLiteContext,
} from '@thinpane/sqlite';

function assertEqual(actual, expected) {
  const [one, other] = [actual, expected].map(value => JSON.stringify(value));
  if (one !== other) {
    throw new Error(`${one} isn't ${other}`);
  }
}

async function assertFails(run, reason) {
  let result;
  try {
    result = await run();
  } catch (error) {
    if (!error.message.includes(reason)) {
      throw error;
    }
    return;
  }
  throw new Error(`${run} returned ${result}`);
}

const COUNT = 'SELECT count(*) AS count FROM notes';

async function queries() {
  const db = await openDatabaseAsync('notes.db');
  assertEqual(db.databasePath, `${defaultDatabaseDirectory}/notes.db`);
  await db.execAsync('CREATE TABLE notes (id INTEGER PRIMARY KEY, text, size); SELECT 1');
  const insert = 'INSERT INTO notes (text, size) VALUES (?, ?)';
  assertEqual(await db.runAsync(insert, 'é👋', 1.5), {lastInsertRowId: 1, changes: 1});
  assertEqual(db.runSync(insert, ['b', true]).lastInsertRowId, 2);
  await db.runAsync('INSERT INTO notes (text) VALUES ($text)', {$text: null});

  const rows = [
    {id: 1, text: 'é👋', size: 1.5},
    {id: 2, text: 'b', size: 1},
    {id: 3, text: null, size: null},
  ];
  assertEqual(await db.getAllAsync('SELECT * FROM notes'), rows);
  assertEqual(db.getAllSync('SELECT * FROM notes WHERE id > ?', 1), rows.slice(1));
  assertEqual(await db.getFirstAsync('SELECT * FROM notes WHERE id = ?', [2]), rows[1]);
  assertEqual(db.getFirstSync('SELECT * FROM notes WHERE id = $id', {$id: 4}), null);
  assertEqual(await db.getAllAsync('SELECT * FROM notes WHERE id = 4'), []);

  // Only a part of a buffer.
  const bytes = new Uint8Array([0, 1, 2, 255]).subarray(1);
  for (const value of [bytes, bytes.slice().buffer]) {
    const {blob, type} = await db.getFirstAsync('SELECT ?1 AS blob, typeof(?1) AS type', value);
    assertEqual([blob instanceof Uint8Array, [...blob], type], [true, [1, 2, 255], 'blob']);
  }

  // In this order, even without waiting for each.
  const texts = Array.from({length: 50}, (_, index) => `${index}`);
  await db.execAsync('DELETE FROM notes');
  for (const text of texts) {
    db.runAsync('INSERT INTO notes (text) VALUES (?)', text);
  }
  const saved = await db.getAllAsync('SELECT text FROM notes ORDER BY id');
  assertEqual(
    saved.map(({text}) => text),
    texts,
  );

  await assertFails(() => db.runAsync('SELEC'), 'syntax error');
  await assertFails(() => db.runSync('SELECT ?', {}, 1), 'argument 3');
  await assertFails(() => deleteDatabaseAsync('notes.db'), "while it's open");
  await db.closeAsync();
  await assertFails(() => db.getAllSync(COUNT), 'closed');
  await deleteDatabaseAsync('notes.db');
}

async function transactions() {
  const db = openDatabaseSync('notes.db', {}, Paths.cache.uri);
  assertEqual(db.databasePath, decodeURI(`${Paths.cache.uri}notes.db`.slice('file://'.length)));
  db.execSync('CREATE TABLE notes (text)');
  const insert = 'INSERT INTO notes VALUES (?)';
  const count = () => db.getFirstSync(COUNT).count;

  await db.withTransactionAsync(async () => {
    await db.runAsync(insert, 'a');
    assertEqual([await db.isInTransactionAsync(), db.isInTransactionSync()], [true, true]);
  });
  assertEqual([count(), await db.isInTransactionAsync()], [1, false]);
  await assertFails(
    () =>
      db.withTransactionAsync(async () => {
        await db.runAsync(insert, 'b');
        throw new Error('changed my mind');
      }),
    'changed my mind',
  );
  await assertFails(
    () =>
      db.withTransactionSync(() => {
        db.runSync(insert, 'b');
        throw new Error('changed my mind');
      }),
    'changed my mind',
  );
  assertEqual(count(), 1);
  db.withTransactionSync(() => db.runSync(insert, 'b'));
  assertEqual(count(), 2);

  // They wait for each other, and so does what isn't part of them.
  const add = () =>
    db.withExclusiveTransactionAsync(async txn => {
      const before = await txn.getFirstAsync(COUNT);
      await txn.runAsync(insert, `${before.count}`);
    });
  await Promise.all([add(), add(), db.runAsync(insert, 'c'), add()]);
  assertEqual(count(), 6);
  await assertFails(
    () =>
      db.withExclusiveTransactionAsync(async txn => {
        await txn.runAsync(insert, 'd');
        assertEqual(db.isInTransactionSync(), false);
        throw new Error('changed my mind');
      }),
    'changed my mind',
  );
  assertEqual(count(), 6);

  let keys;
  const readKeys = async txn => {
    keys = (await txn.getFirstAsync('PRAGMA foreign_keys')).foreign_keys;
  };
  await db.withExclusiveTransactionAsync(readKeys);
  assertEqual(keys, 0);
  await db.execAsync('PRAGMA foreign_keys = ON');
  await db.withExclusiveTransactionAsync(readKeys);
  assertEqual(keys, 1);
  db.closeSync();
  deleteDatabaseSync('notes.db', Paths.cache.uri);
}

async function inMemory() {
  const db = await openDatabaseAsync(':memory:');
  await db.execAsync('CREATE TABLE notes (text)');
  assertEqual(await db.getFirstAsync(COUNT), {count: 0});
  await assertFails(() => db.withExclusiveTransactionAsync(async () => {}), 'in memory');
  await db.closeAsync();
}

// Stays there for the next time.
async function visits() {
  const db = await openDatabaseAsync('visits.db');
  await db.execAsync('CREATE TABLE IF NOT EXISTS visits (at)');
  await db.runAsync('INSERT INTO visits VALUES (?)', Date.now());
  const {count} = await db.getFirstAsync('SELECT count(*) AS count FROM visits');
  // It isn't closed.
  return count;
}

function Databases() {
  const [color, setColor] = useState('white');
  useEffect(() => {
    (async () => {
      await queries();
      await transactions();
      await inMemory();
      return visits();
    })().then(
      count => setColor(count === 1 ? 'lime' : 'blue'),
      error => {
        console.error(error);
        setColor('red');
      },
    );
  }, []);
  return <View style={{flex: 1, backgroundColor: color}} />;
}

AppRegistry.registerComponent('Databases', () => Databases);

let inits = 0;

async function makeTable(db) {
  inits++;
  await db.execAsync('CREATE TABLE IF NOT EXISTS notes (text)');
}

function Count() {
  const db = useSQLiteContext();
  const [count, setCount] = useState();
  const read = async () => setCount((await db.getFirstAsync(COUNT)).count);
  useEffect(() => {
    read();
  }, []);
  const add = async () => {
    await db.runAsync("INSERT INTO notes VALUES ('a')");
    await read();
  };
  const name = db.databasePath.split('/').pop();
  return (
    <>
      <Button title="Add" onPress={add} />
      <Text>{`${name}: ${count}`}</Text>
    </>
  );
}

class Boundary extends Component {
  state = {error: null};

  static getDerivedStateFromError(error) {
    return {error};
  }

  render() {
    const {error} = this.state;
    return error ? <Text>{`Caught: ${error.message}`}</Text> : this.props.children;
  }
}

async function failToInit() {
  throw new Error('no tables');
}

function Providers() {
  const [name, setName] = useState('a.db');
  const [renders, setRenders] = useState(0);
  const [told, setTold] = useState('');
  const [deleted, setDeleted] = useState('');
  // Only works if it was closed.
  const remove = async () => {
    try {
      await deleteDatabaseAsync('a.db');
      setDeleted('Deleted');
    } catch (error) {
      setDeleted(error.message);
    }
  };
  return (
    <View>
      <Button title="Other" onPress={() => setName('b.db')} />
      <Button title="None" onPress={() => setName(null)} />
      <Button title="Delete" onPress={remove} />
      <Button title="Fail" onPress={() => setName('fail')} />
      <Button title="Render" onPress={() => setRenders(renders + 1)} />
      <Text>{`Rendered ${renders}, ${inits} inits`}</Text>
      <Text>{deleted}</Text>
      <Text>{told}</Text>
      {name === 'fail' ? (
        <>
          <SQLiteProvider
            databaseName="c.db"
            onInit={failToInit}
            onError={({message}) => setTold(`Told: ${message}`)}>
            <Text>Never shown</Text>
          </SQLiteProvider>
          <Boundary>
            <SQLiteProvider databaseName="c.db" onInit={failToInit} />
          </Boundary>
        </>
      ) : (
        name && (
          <SQLiteProvider databaseName={name} onInit={db => makeTable(db)}>
            <Count />
          </SQLiteProvider>
        )
      )}
    </View>
  );
}

AppRegistry.registerComponent('DatabaseProviders', () => Providers);
