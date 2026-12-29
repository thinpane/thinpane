import {Directory} from './Directory';
import {Entry} from './Entry';
import {FileHandle, FileMode} from './FileHandle';
import FileSystem, {type EntryInfo, type FileDigestAlgorithm} from './native';

export type FileInfo = EntryInfo;

export interface FileCreateOptions {
  /** Whether to make the folders around it too. */
  intermediates?: boolean;
  /** Whether to replace a file that's there. It fails otherwise. */
  overwrite?: boolean;
}

export enum EncodingType {
  UTF8 = 'utf8',
  Base64 = 'base64',
}

export interface FileWriteOptions {
  /** What a string is. It's text by default, and `base64` is for other data. */
  encoding?: EncodingType | 'utf8' | 'base64';
  /** Whether to add to the end of the file instead of replacing what's in it. */
  append?: boolean;
}

export interface PickFileGeneralOptions {
  /** The folder where the dialog starts. */
  initialUri?: string;
  /** What files it shows, like `application/pdf` or `image/*`. All by default. */
  mimeTypes?: string | string[];
}

export interface PickSingleFileOptions extends PickFileGeneralOptions {
  multipleFiles?: false;
}

export interface PickMultipleFilesOptions extends PickFileGeneralOptions {
  /** Whether the user can pick several files. */
  multipleFiles: true;
}

export type PickFileOptions = PickSingleFileOptions | PickMultipleFilesOptions;

export interface PickSingleFileSuccessResult {
  result: File;
  canceled: false;
}

export interface PickMultipleFilesSuccessResult {
  result: File[];
  canceled: false;
}

export interface PickFileCanceledResult {
  result: null;
  canceled: true;
}

export type PickSingleFileResult = PickSingleFileSuccessResult | PickFileCanceledResult;
export type PickMultipleFilesResult = PickMultipleFilesSuccessResult | PickFileCanceledResult;

/**
 * A file, which doesn't have to be there yet.
 *
 * ```ts
 * const file = new File(Paths.document, 'notes', 'today.txt');
 * file.create({intermediates: true, overwrite: true});
 * await file.write('Hello');
 * ```
 */
export class File extends Entry {
  /** Takes a `file://` address or a full path, and names to add to it. */
  constructor(...uris: (string | File | Directory)[]) {
    super(uris, false);
  }

  /**
   * Has the user pick a file in the system's dialog, or several with `multipleFiles`.
   *
   * ```ts
   * const {result} = await File.pickFileAsync({mimeTypes: 'image/*'});
   * const image = await result?.bytes();
   * ```
   */
  static pickFileAsync(options?: PickSingleFileOptions): Promise<PickSingleFileResult>;
  static pickFileAsync(options: PickMultipleFilesOptions): Promise<PickMultipleFilesResult>;
  static async pickFileAsync(
    options: PickFileOptions = {},
  ): Promise<PickSingleFileResult | PickMultipleFilesResult> {
    const {initialUri, mimeTypes = [], multipleFiles = false} = options;
    const uris = await FileSystem.pick({
      initialUri,
      mimeTypes: typeof mimeTypes === 'string' ? [mimeTypes] : mimeTypes,
      isMultiple: multipleFiles,
      isDirectory: false,
    });
    if (!uris) {
      return {result: null, canceled: true};
    }
    const files = uris.map(uri => new File(uri));
    return multipleFiles
      ? {result: files, canceled: false}
      : {result: files[0]!, canceled: false};
  }

  get parentDirectory(): Directory {
    return new Directory(FileSystem.dirname(this.uri));
  }

  /** With the dot, like `.png`. */
  get extension(): string {
    return FileSystem.extname(this.uri);
  }

  /** In bytes. 0 if it isn't there. */
  get size(): number {
    return this.info().size ?? 0;
  }

  /** When it was last changed, in milliseconds since 1970. `null` if it isn't there. */
  get lastModified(): number | null {
    return this.info().modificationTime ?? null;
  }

  /** In milliseconds since 1970. `null` if it isn't there, or the disk doesn't know. */
  get creationTime(): number | null {
    return this.info().creationTime ?? null;
  }

  /** What its extension says it is, like `image/png`. Empty if it isn't there or unknown. */
  get type(): string {
    return FileSystem.type(this.uri);
  }

  info(): FileInfo {
    return FileSystem.info(this);
  }

  /** Makes an empty file. `write` does it too. */
  create(options?: FileCreateOptions): void {
    FileSystem.createFile(this.uri, options);
  }

  text(): Promise<string> {
    return FileSystem.text(this.uri);
  }

  textSync(): string {
    return FileSystem.textSync(this.uri);
  }

  async json(): Promise<any> {
    return JSON.parse(await this.text());
  }

  base64(): Promise<string> {
    return FileSystem.base64(this.uri);
  }

  base64Sync(): string {
    return FileSystem.base64Sync(this.uri);
  }

  arrayBuffer(): Promise<ArrayBuffer> {
    return FileSystem.bytes(this.uri);
  }

  async bytes(): Promise<Uint8Array<ArrayBuffer>> {
    return new Uint8Array(await FileSystem.bytes(this.uri));
  }

  bytesSync(): Uint8Array<ArrayBuffer> {
    return new Uint8Array(FileSystem.bytesSync(this.uri));
  }

  /** Replaces what's in the file, which it makes if it isn't there. */
  async write(
    content: string | Uint8Array | ArrayBuffer,
    options?: FileWriteOptions,
  ): Promise<void> {
    const append = options?.append ?? false;
    if (typeof content !== 'string') {
      await FileSystem.writeBytes(this.uri, content, append);
    } else if (options?.encoding === 'base64') {
      await FileSystem.writeBase64(this.uri, content, append);
    } else {
      await FileSystem.writeText(this.uri, content, append);
    }
  }

  writeSync(content: string | Uint8Array | ArrayBuffer, options?: FileWriteOptions): void {
    const append = options?.append ?? false;
    if (typeof content !== 'string') {
      FileSystem.writeBytesSync(this.uri, content, append);
    } else if (options?.encoding === 'base64') {
      FileSystem.writeBase64Sync(this.uri, content, append);
    } else {
      FileSystem.writeTextSync(this.uri, content, append);
    }
  }

  /** Of what's in the file, in hexadecimal. */
  digest(algorithm: FileDigestAlgorithm): Promise<string> {
    return FileSystem.digest(this.uri, algorithm);
  }

  /** Opens it to read and write parts of it. It has to be there. */
  open(mode: FileMode = FileMode.ReadWrite): FileHandle {
    return new FileHandle(FileSystem.open(this.uri, mode));
  }
}
