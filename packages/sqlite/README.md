# @thinpane/sqlite

Keeps data of [Thinpane](https://github.com/thinpane/thinpane) apps in SQLite databases, with the
API of [`expo-sqlite`](https://docs.expo.dev/versions/latest/sdk/sqlite/). It comes with SQLite
itself, which adds about 1.6 MB to an app.

```sh
npm install @thinpane/sqlite
```

Add it to `Cargo.toml`:

```toml
[dependencies]
thinpane-sqlite = { path = "node_modules/@thinpane/sqlite" }
```

And to `src/main.rs`:

```rust
native: &[thinpane_sqlite::native],
```

Then use it in JavaScript:

```ts
import * as SQLite from '@thinpane/sqlite';

const db = await SQLite.openDatabaseAsync('notes.db');
await db.execAsync('CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, text TEXT)');
await db.runAsync('INSERT INTO notes (text) VALUES (?)', 'Hello');
console.log(await db.getAllAsync('SELECT * FROM notes'));
await db.closeAsync();
```

## What's different from Expo's

- Every database that's opened has a connection of its own, so `useNewConnection` does nothing.
- Writes wait up to 5 seconds for those of other connections, instead of failing at once.
- `withExclusiveTransactionAsync` can write from the start, so several wait for each other. It fails
  for a database in memory. If `PRAGMA foreign_keys` is on, it's on in there too.
- Only `execAsync` and `execSync` take several statements. The others fail, instead of leaving out
  all but the first.
- Parameters that the query doesn't have make it fail, instead of being left out.
- `SQLiteProvider` doesn't open the database again when `options`, `onInit` or `onError` change.
- Directories can be `file://` addresses too, like `Paths.document.uri` of `@thinpane/file-system`.
- A database's name can't have `..`.

These are missing:

- `assetSource` and `useSuspense` of `SQLiteProvider`.
- Prepared statements, and what needs them: `prepareAsync`, `getEachAsync` and libraries like
  Drizzle.
- `addDatabaseChangeListener`, and with it the option `enableChangeListener`.
- The `sql` template, and the key-value store.
- `serializeAsync`, `deserializeDatabaseAsync`, `backupDatabaseAsync` and `createSessionAsync`.
- `interruptSync`, `loadExtensionAsync` and encryption.
