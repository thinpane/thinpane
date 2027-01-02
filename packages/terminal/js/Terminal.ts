import {useEffect, useLayoutEffect, useRef, useState} from 'react';

import Native from './native';

export interface TerminalSize {
  columns: number;
  rows: number;
}

export interface TerminalOptions {
  /** What the program gets: keys, pastes, the mouse, and answers to what it asked. */
  onData: (data: Uint8Array) => void;
  /** Called when a view shows it for the first time too. It's 80 by 24 until then. */
  onResize?: (size: TerminalSize) => void;
  onTitleChange?: (title: string) => void;
  onBell?: () => void;
  /** How many lines are kept above the screen. 10,000 by default. */
  scrollback?: number;
  /** Lets programs copy. They can never read the clipboard. False by default. */
  allowClipboardWrite?: boolean;
}

// What a terminal has that only this package needs.
interface Internals {
  id: number;
  options: TerminalOptions;
  size: TerminalSize;
  /** Of writes that aren't processed yet, in order. */
  waiting: Array<() => void>;
  onLinkPress?: (url: string) => void;
}

const internals = new WeakMap<Terminal, Internals>();
const open = new Map<number, Internals>();

export function internalsOf(terminal: Terminal): Internals {
  return internals.get(terminal)!;
}

/** The screen and its history. It goes on without a view, like in a tab that isn't shown. */
export class Terminal {
  constructor(options: TerminalOptions) {
    const {scrollback = 10_000, allowClipboardWrite = false} = options;
    const id = Native.create(Math.max(0, Math.round(scrollback)), allowClipboardWrite);
    const own = {id, options, size: {columns: 80, rows: 24}, waiting: []};
    internals.set(this, own);
    open.set(id, own);
  }

  get columns(): number {
    return internalsOf(this).size.columns;
  }

  get rows(): number {
    return internalsOf(this).size.rows;
  }

  /**
   * Takes output, cut anywhere. Resolves once it's processed: wait for that before reading more, so
   * that it doesn't pile up.
   *
   * With `isReplay`, nothing in it is answered. That's for output from before, as its program isn't
   * there to get the answers.
   */
  write(
    data: string | ArrayBuffer | Uint8Array,
    {isReplay = false}: {isReplay?: boolean} = {},
  ): Promise<void> {
    const {id, waiting} = internalsOf(this);
    if (!open.has(id)) {
      return Promise.resolve();
    }
    if (typeof data === 'string') {
      Native.writeText(id, data, isReplay);
    } else {
      Native.write(id, data, isReplay);
    }
    return new Promise(resolve => waiting.push(resolve));
  }

  /** Pastes text as if the user did. */
  paste(text: string): void {
    Native.paste(internalsOf(this).id, text);
  }

  /** Empty if nothing is selected. */
  getSelection(): string {
    return Native.getSelection(internalsOf(this).id);
  }

  selectAll(): void {
    Native.selectAll(internalsOf(this).id);
  }

  clearSelection(): void {
    Native.clearSelection(internalsOf(this).id);
  }

  /** Scrolls through the history, down by this many rows or up if it's negative. */
  scrollBy(rows: number): void {
    Native.scrollBy(internalsOf(this).id, Math.round(rows));
  }

  scrollToEnd(): void {
    Native.scrollToEnd(internalsOf(this).id);
  }

  /**
   * Removes the history and all but the line with the cursor. If a program arranges the screen
   * itself, that stays as it is.
   */
  clear(): void {
    Native.clear(internalsOf(this).id);
  }

  /** Makes it as it was at first, for when a program left it in a bad state. */
  reset(): void {
    Native.reset(internalsOf(this).id);
  }

  /** Frees its memory. It can't be used after that. */
  close(): void {
    const {id, waiting} = internalsOf(this);
    open.delete(id);
    Native.close(id);
    waiting.splice(0).forEach(resolve => resolve());
  }
}

Native.onData(([id, data]) => open.get(id)?.options.onData(new Uint8Array(data)));
Native.onWritten(id => open.get(id)?.waiting.shift()?.());
Native.onResize(([id, columns, rows]) => {
  const own = open.get(id);
  if (own) {
    own.size = {columns, rows};
    own.options.onResize?.({columns, rows});
  }
});
Native.onTitleChange(([id, title]) => open.get(id)?.options.onTitleChange?.(title));
Native.onBell(id => open.get(id)?.options.onBell?.());
Native.onLinkPress(([id, url]) => open.get(id)?.onLinkPress?.(url));

/**
 * One that's closed with the component. The functions in `options` can change, and the rest is only
 * for the start.
 */
export function useTerminal(options: TerminalOptions): Terminal {
  const [terminal] = useState(() => new Terminal(options));
  useLayoutEffect(() => {
    internalsOf(terminal).options = options;
  });
  // Strict mode runs effects twice, with the same terminal.
  const closing = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    clearTimeout(closing.current);
    return () => {
      closing.current = setTimeout(() => terminal.close());
    };
  }, [terminal]);
  return terminal;
}
