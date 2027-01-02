// Shows terminals, and turns what the user does into what programs expect.

export type {TerminalColors} from './colors';
export {
  Terminal,
  useTerminal,
  type TerminalDataInfo,
  type TerminalOptions,
  type TerminalSize,
} from './Terminal';
export {TerminalView, type TerminalViewProps, type TerminalViewRef} from './TerminalView';
