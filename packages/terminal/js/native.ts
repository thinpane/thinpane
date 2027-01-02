import {TurboModuleRegistry, type EventSubscription, type TurboModule} from 'react-native';

type Listen<Value> = (listener: (value: Value) => void) => EventSubscription;

type Grid = [columns: number, rows: number];

// Everything has the terminal's number.
interface Spec extends TurboModule {
  readonly onData: Listen<[id: number, data: ArrayBuffer, isAnswer: boolean]>;
  readonly onWritten: Listen<number>;
  readonly onResize: Listen<[id: number, size: Grid, fits: Grid | null]>;
  readonly onTitleChange: Listen<[id: number, title: string]>;
  readonly onBell: Listen<number>;
  readonly onLinkPress: Listen<[id: number, url: string]>;
  create(scrollback: number, allowClipboardWrite: boolean): number;
  write(id: number, data: ArrayBuffer | Uint8Array, isReplay: boolean): void;
  writeText(id: number, data: string, isReplay: boolean): void;
  setMaxSize(id: number, size: Grid | null): void;
  paste(id: number, text: string): void;
  getSelection(id: number): string;
  selectAll(id: number): void;
  clearSelection(id: number): void;
  scrollBy(id: number, rows: number): void;
  scrollToEnd(id: number): void;
  clear(id: number): void;
  reset(id: number): void;
  close(id: number): void;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneTerminal');
