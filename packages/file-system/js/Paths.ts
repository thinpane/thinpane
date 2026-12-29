import {Directory} from './Directory';
import type {File} from './File';
import FileSystem from './native';

type Path = string | File | Directory;

export interface PathInfo {
  exists: boolean;
  /** `null` if there's nothing. */
  isDirectory: boolean | null;
}

function toText(path: Path): string {
  return typeof path === 'string' ? path : path.uri;
}

/** The app's folders, and functions for addresses and paths. */
export class Paths {
  /** For what can be made again. The user or the system may delete it. */
  static get cache(): Directory {
    return new Directory(FileSystem.cacheFolder());
  }

  /** For what the app keeps. It isn't where the user's own documents are. */
  static get document(): Directory {
    return new Directory(FileSystem.documentFolder());
  }

  /** Where the program is, with the files that come with it. */
  static get bundle(): Directory {
    return new Directory(FileSystem.bundleFolder());
  }

  /** Of the disk with `document`, in bytes. */
  static get totalDiskSpace(): number {
    return FileSystem.totalSpace();
  }

  static get availableDiskSpace(): number {
    return FileSystem.availableSpace();
  }

  static info(...uris: string[]): PathInfo {
    const isDirectory = FileSystem.isDirectory(FileSystem.join(uris));
    return {exists: isDirectory != null, isDirectory};
  }

  static join(...paths: Path[]): string {
    return FileSystem.join(paths.map(toText));
  }

  /** The path that leads from one to the other. */
  static relative(from: Path, to: Path): string {
    return FileSystem.relative(toText(from), toText(to));
  }

  static isAbsolute(path: Path): boolean {
    return FileSystem.isAbsolute(toText(path));
  }

  /** Without `.` and `..`. */
  static normalize(path: Path): string {
    return FileSystem.normalize(toText(path));
  }

  static dirname(path: Path): string {
    return FileSystem.dirname(toText(path));
  }

  /** The name at the end, without `ext` if it ends with that. */
  static basename(path: Path, ext?: string): string {
    return FileSystem.basename(toText(path), ext);
  }

  /** With the dot. */
  static extname(path: Path): string {
    return FileSystem.extname(toText(path));
  }

  static parse(path: Path): {
    root: string;
    dir: string;
    base: string;
    ext: string;
    name: string;
  } {
    return FileSystem.parse(toText(path));
  }
}
