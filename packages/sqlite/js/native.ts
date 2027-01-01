import {TurboModuleRegistry, type TurboModule} from 'react-native';

import type {SQLiteBindParams} from './params';
import type {SQLiteRunResult} from './SQLiteDatabase';

export interface Rows {
  columns: string[];
  values: unknown[][];
}

interface Spec extends TurboModule {
  defaultDirectory(): string;
  resolve(name: string, directory?: string): string;
  open(path: string): Promise<number>;
  openSync(path: string): number;
  close(id: number): Promise<void>;
  closeSync(id: number): void;
  delete(path: string): Promise<void>;
  deleteSync(path: string): void;
  exec(id: number, source: string): Promise<void>;
  execSync(id: number, source: string): void;
  run(id: number, source: string, params: SQLiteBindParams): Promise<SQLiteRunResult>;
  runSync(id: number, source: string, params: SQLiteBindParams): SQLiteRunResult;
  rows(id: number, source: string, params: SQLiteBindParams, onlyFirst: boolean): Promise<Rows>;
  rowsSync(id: number, source: string, params: SQLiteBindParams, onlyFirst: boolean): Rows;
  isInTransaction(id: number): Promise<boolean>;
  isInTransactionSync(id: number): boolean;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneSQLite');
