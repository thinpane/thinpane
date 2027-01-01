import {TurboModuleRegistry, type TurboModule} from 'react-native';

/** What the module takes for a `File` or a `Directory`. */
export interface EntryName {
  uri: string;
  isDirectory: boolean;
}

export interface CreateOptions {
  intermediates?: boolean;
  overwrite?: boolean;
  idempotent?: boolean;
}

export interface PickOptions {
  initialUri?: string;
  mimeTypes: string[];
  isMultiple: boolean;
  isDirectory: boolean;
}

export interface EntryInfo {
  exists: boolean;
  /** Its address. */
  uri?: string;
  /** In bytes. That of a folder is that of all files in it. */
  size?: number;
  /** In milliseconds since 1970. */
  modificationTime?: number;
  /** In milliseconds since 1970, if the disk knows it. */
  creationTime?: number;
}

export type FileDigestAlgorithm = 'MD5' | 'SHA-1' | 'SHA-256' | 'SHA-384' | 'SHA-512';

interface Spec extends TurboModule {
  resolve(parts: string[], isDirectory: boolean): string;
  child(folder: string, name: string, isDirectory: boolean): string;
  path(uri: string): string;
  join(parts: string[]): string;
  relative(from: string, to: string): string;
  isAbsolute(path: string): boolean;
  normalize(path: string): string;
  dirname(path: string): string;
  basename(path: string, ending?: string): string;
  extname(path: string): string;
  parse(path: string): {root: string; dir: string; base: string; ext: string; name: string};
  cacheFolder(): string;
  documentFolder(): string;
  bundleFolder(): string;
  totalSpace(): number;
  availableSpace(): number;

  exists(entry: EntryName): boolean;
  isDirectory(uri: string): boolean | null;
  info(entry: EntryName): EntryInfo & {files?: string[]};
  type(uri: string): string;
  createFile(uri: string, options?: CreateOptions): void;
  createDirectory(uri: string, options?: CreateOptions): void;
  list(uri: string): EntryName[];
  delete(entry: EntryName): void;
  rename(entry: EntryName, name: string): string;
  copySync(entry: EntryName, to: EntryName, overwrite: boolean): string;
  moveSync(entry: EntryName, to: EntryName, overwrite: boolean): string;
  copy(entry: EntryName, to: EntryName, overwrite: boolean): Promise<string>;
  move(entry: EntryName, to: EntryName, overwrite: boolean): Promise<string>;

  /** `null` if the user cancels it. */
  pick(options: PickOptions): Promise<string[] | null>;

  textSync(uri: string): string;
  base64Sync(uri: string): string;
  bytesSync(uri: string): ArrayBuffer;
  writeTextSync(uri: string, text: string, append: boolean): void;
  writeBase64Sync(uri: string, text: string, append: boolean): void;
  writeBytesSync(uri: string, bytes: Uint8Array | ArrayBuffer, append: boolean): void;
  text(uri: string): Promise<string>;
  base64(uri: string): Promise<string>;
  bytes(uri: string): Promise<ArrayBuffer>;
  writeText(uri: string, text: string, append: boolean): Promise<void>;
  writeBase64(uri: string, text: string, append: boolean): Promise<void>;
  writeBytes(uri: string, bytes: Uint8Array | ArrayBuffer, append: boolean): Promise<void>;
  digest(uri: string, algorithm: FileDigestAlgorithm): Promise<string>;

  open(uri: string, mode: string): number;
  close(handle: number): void;
  readHandleSync(handle: number, length: number): ArrayBuffer;
  writeHandleSync(handle: number, bytes: Uint8Array): void;
  readHandle(handle: number, length: number): Promise<ArrayBuffer>;
  writeHandle(handle: number, bytes: Uint8Array): Promise<void>;
  seek(handle: number, offset: number): void;
  offset(handle: number): number | null;
  size(handle: number): number | null;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneFileSystem');
