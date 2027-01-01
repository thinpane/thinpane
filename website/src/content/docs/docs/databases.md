---
title: Databases
description: Keep data in SQLite databases, with the API of expo-sqlite.
---

`@thinpane/sqlite` keeps an app's data in [SQLite](https://sqlite.org) databases. It has the API of
[`expo-sqlite`](https://docs.expo.dev/versions/latest/sdk/sqlite/), in a package of its own:

```sh
npm install @thinpane/sqlite
```

:::note
It's only tested on Linux. On Windows and macOS, it hasn't been tried yet.
:::

Add its Rust part to `Cargo.toml`. It comes with SQLite itself, which adds about 1.6 MB to your
app:

```toml title="Cargo.toml"
[dependencies]
thinpane-sqlite = { path = "node_modules/@thinpane/sqlite" }
```

And to the app in `src/main.rs`:

```rust
native: &[thinpane_sqlite::native],
```

## Reading and writing

```ts
import * as SQLite from '@thinpane/sqlite';

interface Note {
  id: number;
  text: string;
}

const db = await SQLite.openDatabaseAsync('notes.db');
await db.execAsync(`
  PRAGMA journal_mode = WAL;
  CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT);
`);

const {lastInsertRowId} = await db.runAsync('INSERT INTO notes (text) VALUES (?)', 'Hello');
const note = await db.getFirstAsync<Note>('SELECT * FROM notes WHERE id = ?', lastInsertRowId);
const notes = await db.getAllAsync<Note>('SELECT * FROM notes');
```

- `execAsync` runs one or more statements. It can't fill in values, so never put in there what the
  user wrote.
- `runAsync` runs one that changes something, and gives `lastInsertRowId` and `changes`.
- `getFirstAsync` gives a row, or `null` if there's none, and `getAllAsync` gives all of them.
- `closeAsync` closes the database. Those still open are closed when the app ends.

They run on another thread, in the order you call them. Each also has a version that ends with
`Sync`. It makes the app wait, so it's only for quick ones.

## Filling in values

Values go one after the other, in a list, or in an object if they have names:

```ts
await db.runAsync('UPDATE notes SET text = ? WHERE id = ?', 'Bye', 1);
await db.runAsync('UPDATE notes SET text = ? WHERE id = ?', ['Bye', 1]);
await db.runAsync('UPDATE notes SET text = $text WHERE id = $id', {$text: 'Bye', $id: 1});
```

They can be strings, numbers, `null`, booleans, which are saved as `1` and `0`, and binary data,
which is read as a `Uint8Array`. Whole numbers above `Number.MAX_SAFE_INTEGER` are rounded when
they're read.

## Transactions

Either all that's done in a transaction is kept or, if something in it fails, nothing:

```ts
await db.withExclusiveTransactionAsync(async txn => {
  await txn.runAsync('DELETE FROM notes');
  await txn.runAsync('INSERT INTO notes (text) VALUES (?)', 'The only one');
});
```

- Only what's done with `txn` is part of it. Don't write with `db` in there: that waits for the
  transaction, and fails after 5 seconds.
- `txn` has a connection of its own. Of what a `PRAGMA` set for `db`, it only has `foreign_keys`.
- `withTransactionAsync` uses `db` itself. What else the app does with `db` meanwhile is part of it
  too.

Many writes are also much faster in a transaction than one by one.

## In components

`SQLiteProvider` opens a database for the components in it, and closes it when it goes away:

```tsx title="App.tsx"
import {useEffect, useState} from 'react';
import {Text} from 'react-native';
import {SQLiteProvider, useSQLiteContext, type SQLiteDatabase} from '@thinpane/sqlite';

async function migrate(db: SQLiteDatabase) {
  await db.execAsync('CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT)');
}

export default function App() {
  return (
    <SQLiteProvider databaseName="notes.db" onInit={migrate}>
      <Notes />
    </SQLiteProvider>
  );
}

function Notes() {
  const db = useSQLiteContext();
  const [texts, setTexts] = useState<string[]>([]);
  useEffect(() => {
    db.getAllAsync<{text: string}>('SELECT text FROM notes').then(notes =>
      setTexts(notes.map(({text}) => text)),
    );
  }, [db]);
  return <Text>{texts.join(', ') || 'No notes'}</Text>;
}
```

- Nothing in it is shown until the database is open and `onInit` is done.
- `directory` and `options` are those of `openDatabaseAsync`.
- `onError` is told when opening it or `onInit` fails. Without it, the error is thrown for an error
  boundary.

## Where they are

Databases are in the folder `SQLite` with the app's data, which is `defaultDatabaseDirectory`. For
another folder, give its path or address:

```ts
import {Paths} from '@thinpane/file-system';

const cache = await SQLite.openDatabaseAsync('cache.db', {}, Paths.cache.uri);
```

- With `:memory:` as its name, a database is only in memory, and gone once it's closed.
- `deleteDatabaseAsync` deletes one, which has to be closed.

## What's missing

There are no prepared statements, which libraries like Drizzle need, and nothing tells when data
changes. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/sqlite#whats-different-from-expos).
