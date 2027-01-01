import SQLite from './native';
import {
  toObjects,
  toParams,
  type SQLiteBindParams,
  type SQLiteVariadicBindParams,
} from './params';

export interface SQLiteOpenOptions {
  /** Does nothing here, as every database that's opened has a connection of its own. */
  useNewConnection?: boolean;
}

export interface SQLiteRunResult {
  /** The ID of the row that was inserted last, by this or an earlier query. */
  lastInsertRowId: number;
  /** How many rows the last `INSERT`, `UPDATE` or `DELETE` changed. */
  changes: number;
}

/**
 * An open database. What ends with `Async` runs on another thread, one after the other. What ends
 * with `Sync` makes the app wait, and goes before those that haven't started yet.
 */
export class SQLiteDatabase {
  readonly databasePath: string;
  readonly options: SQLiteOpenOptions;
  #id: number;
  /** Ends with the last call. */
  #last: Promise<unknown> = Promise.resolve();

  /** @hidden */
  constructor(databasePath: string, options: SQLiteOpenOptions, id: number) {
    this.databasePath = databasePath;
    this.options = options;
    this.#id = id;
  }

  #queue<T>(call: () => Promise<T>): Promise<T> {
    const result = this.#last.then(call);
    this.#last = result.catch(() => {});
    return result;
  }

  /** What was called before finishes first. */
  closeAsync(): Promise<void> {
    return this.#queue(() => SQLite.close(this.#id));
  }

  closeSync(): void {
    SQLite.closeSync(this.#id);
  }

  /** Runs one or more statements, which can't have parameters. */
  execAsync(source: string): Promise<void> {
    return this.#queue(() => SQLite.exec(this.#id, source));
  }

  execSync(source: string): void {
    SQLite.execSync(this.#id, source);
  }

  /** Runs a statement, for what it changes. */
  runAsync(source: string, params: SQLiteBindParams): Promise<SQLiteRunResult>;
  runAsync(source: string, ...params: SQLiteVariadicBindParams): Promise<SQLiteRunResult>;
  runAsync(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): Promise<SQLiteRunResult> {
    return this.#queue(() => SQLite.run(this.#id, source, toParams(params)));
  }

  runSync(source: string, params: SQLiteBindParams): SQLiteRunResult;
  runSync(source: string, ...params: SQLiteVariadicBindParams): SQLiteRunResult;
  runSync(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): SQLiteRunResult {
    return SQLite.runSync(this.#id, source, toParams(params));
  }

  /** The first row, or `null` if there's none. */
  getFirstAsync<T>(source: string, params: SQLiteBindParams): Promise<T | null>;
  getFirstAsync<T>(source: string, ...params: SQLiteVariadicBindParams): Promise<T | null>;
  async getFirstAsync<T>(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): Promise<T | null> {
    const rows = await this.#queue(() => SQLite.rows(this.#id, source, toParams(params), true));
    return toObjects<T>(rows)[0] ?? null;
  }

  getFirstSync<T>(source: string, params: SQLiteBindParams): T | null;
  getFirstSync<T>(source: string, ...params: SQLiteVariadicBindParams): T | null;
  getFirstSync<T>(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): T | null {
    return toObjects<T>(SQLite.rowsSync(this.#id, source, toParams(params), true))[0] ?? null;
  }

  /** All rows, as objects with the names of the columns. */
  getAllAsync<T>(source: string, params: SQLiteBindParams): Promise<T[]>;
  getAllAsync<T>(source: string, ...params: SQLiteVariadicBindParams): Promise<T[]>;
  async getAllAsync<T>(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): Promise<T[]> {
    return toObjects(
      await this.#queue(() => SQLite.rows(this.#id, source, toParams(params), false)),
    );
  }

  getAllSync<T>(source: string, params: SQLiteBindParams): T[];
  getAllSync<T>(source: string, ...params: SQLiteVariadicBindParams): T[];
  getAllSync<T>(
    source: string,
    ...params: [SQLiteBindParams] | SQLiteVariadicBindParams
  ): T[] {
    return toObjects(SQLite.rowsSync(this.#id, source, toParams(params), false));
  }

  isInTransactionAsync(): Promise<boolean> {
    return this.#queue(() => SQLite.isInTransaction(this.#id));
  }

  isInTransactionSync(): boolean {
    return SQLite.isInTransactionSync(this.#id);
  }

  /**
   * Keeps all that's done in the task, or nothing if it fails. What else uses this database
   * meanwhile is part of it too. `withExclusiveTransactionAsync` doesn't have that problem.
   */
  async withTransactionAsync(task: () => Promise<void>): Promise<void> {
    await this.#transact('BEGIN', task);
  }

  withTransactionSync(task: () => void): void {
    this.execSync('BEGIN');
    try {
      task();
      this.execSync('COMMIT');
    } catch (error) {
      try {
        this.execSync('ROLLBACK');
      } catch {
        // SQLite does it by itself after some errors.
      }
      throw error;
    }
  }

  /**
   * Like `withTransactionAsync`, but only what's done with `txn` is part of it. Other writes to the
   * database wait until it's done, and fail after 5 seconds.
   */
  async withExclusiveTransactionAsync(
    task: (txn: SQLiteDatabase) => Promise<void>,
  ): Promise<void> {
    if (this.databasePath === ':memory:') {
      throw new Error("A database in memory can't have exclusive transactions.");
    }
    const keys = await this.getFirstAsync<{foreign_keys: number}>('PRAGMA foreign_keys');
    const id = await SQLite.open(this.databasePath);
    const txn = new SQLiteDatabase(this.databasePath, this.options, id);
    try {
      // The task can't turn them on, as SQLite ignores that in a transaction.
      await txn.execAsync(`PRAGMA foreign_keys = ${keys?.foreign_keys}`);
      // It can write from the start, so it never fails halfway because of another one.
      await txn.#transact('BEGIN IMMEDIATE', () => task(txn));
    } finally {
      await txn.closeAsync();
    }
  }

  async #transact(begin: string, task: () => Promise<void>): Promise<void> {
    await this.execAsync(begin);
    try {
      await task();
      await this.execAsync('COMMIT');
    } catch (error) {
      try {
        await this.execAsync('ROLLBACK');
      } catch {
        // As above.
      }
      throw error;
    }
  }
}
