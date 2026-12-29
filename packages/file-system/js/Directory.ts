import {Entry} from './Entry';
import {File} from './File';
import FileSystem, {type EntryInfo} from './native';

export interface DirectoryInfo extends EntryInfo {
  /** The names of what's in it. */
  files?: string[];
}

export interface DirectoryCreateOptions {
  /** Whether to make the folders around it too. */
  intermediates?: boolean;
  /** Whether to replace a folder that's there, and all that's in it, with an empty one. */
  overwrite?: boolean;
  /** Whether to keep a folder that's there. Without this and `overwrite`, it fails. */
  idempotent?: boolean;
}

/**
 * A folder, which doesn't have to be there yet.
 *
 * ```ts
 * const folder = new Directory(Paths.cache, 'thumbnails');
 * folder.create({idempotent: true});
 * ```
 */
export class Directory extends Entry {
  /** Takes a `file://` address or a full path, and names to add to it. */
  constructor(...uris: (string | File | Directory)[]) {
    super(uris, true);
  }

  /**
   * Has the user pick a folder in the system's dialog, which starts in `initialUri`. Fails if
   * they cancel it, with `ERR_PICKER_CANCELLED` as the error's `code`.
   */
  static async pickDirectoryAsync(initialUri?: string): Promise<Directory> {
    const uris = await FileSystem.pick({
      initialUri,
      mimeTypes: [],
      isMultiple: false,
      isDirectory: true,
    });
    if (!uris) {
      // Expo's code on Android. It has another on iOS.
      throw Object.assign(new Error('The user canceled the dialog'), {
        code: 'ERR_PICKER_CANCELLED',
      });
    }
    return new Directory(uris[0]!);
  }

  get parentDirectory(): Directory {
    return new Directory(FileSystem.dirname(this.uri));
  }

  /** Of all files in it, in bytes. `null` if it isn't there. */
  get size(): number | null {
    return this.info().size ?? null;
  }

  info(): DirectoryInfo {
    return FileSystem.info(this);
  }

  create(options?: DirectoryCreateOptions): void {
    FileSystem.createDirectory(this.uri, options);
  }

  /** Makes an empty file in it. The type is only for phones. */
  createFile(name: string, _mimeType: string | null = null): File {
    const file = new File(FileSystem.child(this.uri, name, false));
    file.create();
    return file;
  }

  createDirectory(name: string): Directory {
    const directory = new Directory(FileSystem.child(this.uri, name, true));
    directory.create();
    return directory;
  }

  /** What's in it, in no order. */
  list(): (File | Directory)[] {
    return FileSystem.list(this.uri).map(({uri, isDirectory}) =>
      isDirectory ? new Directory(uri) : new File(uri),
    );
  }
}
