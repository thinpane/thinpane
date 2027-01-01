import FileSystem, {type EntryName} from './native';

export interface RelocationOptions {
  /** Whether to replace what's there. It fails otherwise. */
  overwrite?: boolean;
}

/** What files and folders have in common. */
export abstract class Entry implements EntryName {
  /** Its address, which starts with `file://`. It changes when this is moved or renamed. */
  readonly uri: string;
  /** @hidden */
  readonly isDirectory: boolean;

  /** @hidden */
  constructor(parts: (string | Entry)[], isDirectory: boolean) {
    const texts = parts.map(part => (typeof part === 'string' ? part : part.uri));
    this.uri = FileSystem.resolve(texts, isDirectory);
    this.isDirectory = isDirectory;
  }

  /**
   * The same place as the system writes it, like `/home/me/a note.txt`, for other programs and for
   * showing it. A folder's has no slash at the end.
   */
  get path(): string {
    return FileSystem.path(this.uri);
  }

  /** With the extension. */
  get name(): string {
    return FileSystem.basename(this.uri);
  }

  /** Whether it's there, and not a file instead of a folder or the other way around. */
  get exists(): boolean {
    return FileSystem.exists(this);
  }

  /** Deletes it for good, and all that's in a folder. */
  delete(): void {
    FileSystem.delete(this);
  }

  /** Copies it into a folder that's there, or else to exactly this place. */
  async copy(destination: Entry, options?: RelocationOptions): Promise<void> {
    await FileSystem.copy(this, destination, options?.overwrite ?? false);
  }

  copySync(destination: Entry, options?: RelocationOptions): void {
    FileSystem.copySync(this, destination, options?.overwrite ?? false);
  }

  /** Moves it into a folder that's there, or else to exactly this place. */
  async move(destination: Entry, options?: RelocationOptions): Promise<void> {
    this.#setUri(await FileSystem.move(this, destination, options?.overwrite ?? false));
  }

  moveSync(destination: Entry, options?: RelocationOptions): void {
    this.#setUri(FileSystem.moveSync(this, destination, options?.overwrite ?? false));
  }

  /** Changes its name, but not the folder it's in. */
  rename(newName: string): void {
    this.#setUri(FileSystem.rename(this, newName));
  }

  #setUri(uri: string): void {
    (this as {uri: string}).uri = uri;
  }
}
