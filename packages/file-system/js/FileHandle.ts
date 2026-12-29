import FileSystem from './native';

export enum FileMode {
  /** From the start. */
  ReadWrite = 'rw',
  ReadOnly = 'r',
  /** Writes over what's there, from the start. */
  WriteOnly = 'w',
  /** Writes from the end on. */
  Append = 'wa',
  /** Empties the file first. */
  Truncate = 'wt',
}

/**
 * An open file, from `file.open()`, to read and write parts of it. It has to be closed. To be
 * sure of the order, wait for one call before the next.
 */
export class FileHandle {
  #id: number;

  /** @hidden */
  constructor(id: number) {
    this.#id = id;
  }

  /** Where the next bytes are read or written. `null` once it's closed. */
  get offset(): number | null {
    return FileSystem.offset(this.#id);
  }

  set offset(offset: number) {
    FileSystem.seek(this.#id, offset);
  }

  /** Of the file, in bytes. `null` once it's closed. */
  get size(): number | null {
    return FileSystem.size(this.#id);
  }

  close(): void {
    FileSystem.close(this.#id);
  }

  /** Reads as many bytes, or fewer if the file ends before. */
  async readBytes(length: number): Promise<Uint8Array<ArrayBuffer>> {
    return new Uint8Array(await FileSystem.readHandle(this.#id, length));
  }

  readBytesSync(length: number): Uint8Array<ArrayBuffer> {
    return new Uint8Array(FileSystem.readHandleSync(this.#id, length));
  }

  async writeBytes(bytes: Uint8Array): Promise<void> {
    await FileSystem.writeHandle(this.#id, bytes);
  }

  writeBytesSync(bytes: Uint8Array): void {
    FileSystem.writeHandleSync(this.#id, bytes);
  }
}
