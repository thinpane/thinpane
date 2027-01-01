// SQLite databases, with the API of `expo-sqlite`.

import SQLite from './native';
import {SQLiteDatabase, type SQLiteOpenOptions} from './SQLiteDatabase';

export {
  SQLiteDatabase,
  type SQLiteOpenOptions,
  type SQLiteRunResult,
} from './SQLiteDatabase';
export type {
  SQLiteBindParams,
  SQLiteBindValue,
  SQLiteVariadicBindParams,
} from './params';

/** The path of the folder with the app's databases. */
export const defaultDatabaseDirectory: string = SQLite.defaultDirectory();

/**
 * Opens a database, which is made if it isn't there. `:memory:` is one that's gone once it's
 * closed. The directory is a path or a `file://` address.
 */
export async function openDatabaseAsync(
  databaseName: string,
  options: SQLiteOpenOptions = {},
  directory?: string,
): Promise<SQLiteDatabase> {
  const path = SQLite.resolve(databaseName, directory);
  return new SQLiteDatabase(path, options, await SQLite.open(path));
}

export function openDatabaseSync(
  databaseName: string,
  options: SQLiteOpenOptions = {},
  directory?: string,
): SQLiteDatabase {
  const path = SQLite.resolve(databaseName, directory);
  return new SQLiteDatabase(path, options, SQLite.openSync(path));
}

/** Fails if it's still open, or isn't there. */
export async function deleteDatabaseAsync(
  databaseName: string,
  directory?: string,
): Promise<void> {
  await SQLite.delete(SQLite.resolve(databaseName, directory));
}

export function deleteDatabaseSync(databaseName: string, directory?: string): void {
  SQLite.deleteSync(SQLite.resolve(databaseName, directory));
}
