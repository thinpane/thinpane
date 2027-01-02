import {
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  type ComponentRef,
  type ReactElement,
  type Ref,
} from 'react';
import {useColorScheme, type ViewProps} from 'react-native';

import {complete, type TerminalColors} from './colors';
import {internalsOf, type Terminal} from './Terminal';
import NativeTerminal from './TerminalNativeComponent';

export interface TerminalViewRef {
  focus(): void;
  blur(): void;
}

export interface TerminalViewProps extends Omit<ViewProps, 'children' | 'focusable'> {
  ref?: Ref<TerminalViewRef>;
  terminal: Terminal;
  /** The system's monospaced font by default. */
  fontFamily?: string;
  /** 14 by default. */
  fontSize?: number;
  /** As a multiple of the font's own. */
  lineHeight?: number;
  /** Those left out follow the light or dark look of the app. */
  colors?: TerminalColors;
  autoFocus?: boolean;
  /**
   * Called for Ctrl or Command and a click on a link. Without it, there are no links. Programs can
   * have links to anything, so check what they open.
   */
  onLinkPress?: (url: string) => void;
}

const NO_COLORS: TerminalColors = {};

/** Shows a terminal, which gets as many columns and rows as fit. */
export function TerminalView({
  ref,
  terminal,
  fontFamily = 'monospace',
  fontSize = 14,
  lineHeight = 1,
  colors = NO_COLORS,
  autoFocus = false,
  onLinkPress,
  ...props
}: TerminalViewProps): ReactElement {
  const view = useRef<ComponentRef<typeof NativeTerminal>>(null);
  const isDark = useColorScheme() === 'dark';
  const nativeColors = useMemo(() => complete(colors, isDark), [colors, isDark]);
  const own = internalsOf(terminal);

  useImperativeHandle(ref, () => ({
    focus: () => view.current?.focus(),
    blur: () => view.current?.blur(),
  }), []);
  useLayoutEffect(() => {
    own.onLinkPress = onLinkPress;
  }, [own, onLinkPress]);
  useEffect(() => {
    if (autoFocus) {
      view.current?.focus();
    }
    // Only when it appears, like in a `TextInput`.
  }, [own]);

  return (
    <NativeTerminal
      {...props}
      // Only `View` itself knows these.
      accessibilityLabel={props['aria-label'] ?? props.accessibilityLabel}
      accessibilityLabelledBy={props['aria-labelledby'] ?? props.accessibilityLabelledBy}
      {...nativeColors}
      key={own.id}
      ref={view}
      focusable
      terminal={own.id}
      fontFamily={fontFamily}
      fontSize={fontSize}
      lineHeight={lineHeight}
      hasLinks={onLinkPress !== undefined}
    />
  );
}
