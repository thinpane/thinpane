import type {ColorValue} from 'react-native';

import type {NativeProps} from './TerminalNativeComponent';

type NativeColors = Pick<
  NativeProps,
  'textColor' | 'background' | 'cursor' | 'cursorText' | 'selection' | 'palette'
>;

/** Each of them can be left out. */
export interface TerminalColors {
  text?: ColorValue;
  background?: ColorValue;
  /** The text's color by default. */
  cursor?: ColorValue;
  /** The letter that the cursor covers. The background's color by default. */
  cursorText?: ColorValue;
  /** Behind what's selected. */
  selection?: ColorValue;
  /**
   * The 16 that programs know by number: black, red, green, yellow, blue, magenta, cyan and white,
   * and then a brighter one of each.
   */
  palette?: readonly ColorValue[];
}

const LIGHT = {
  text: '#1f2328',
  background: '#ffffff',
  selection: '#b6d6fd',
  palette: [
    '#24292f', '#cf222e', '#116329', '#7d4e00', '#0969da', '#8250df', '#1b7c83', '#6e7781',
    '#57606a', '#a40e26', '#1a7f37', '#9a6700', '#218bff', '#a475f9', '#3192aa', '#8c959f',
  ],
};

const DARK = {
  text: '#e6edf3',
  background: '#0d1117',
  selection: '#264f78',
  palette: [
    '#484f58', '#ff7b72', '#3fb950', '#d29922', '#58a6ff', '#bc8cff', '#39c5cf', '#b1bac4',
    '#6e7681', '#ffa198', '#56d364', '#e3b341', '#79c0ff', '#d2a8ff', '#56d4dd', '#ffffff',
  ],
};

/** What the component takes. */
export function complete(colors: TerminalColors, isDark: boolean): NativeColors {
  const defaults = isDark ? DARK : LIGHT;
  return {
    textColor: colors.text ?? defaults.text,
    background: colors.background ?? defaults.background,
    cursor: colors.cursor,
    cursorText: colors.cursorText,
    selection: colors.selection ?? defaults.selection,
    palette: defaults.palette.map((color, index) => colors.palette?.[index] ?? color),
  };
}
