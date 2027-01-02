import {useEffect, useState} from 'react';
import {AppRegistry, Linking, StyleSheet, TurboModuleRegistry, useColorScheme, View} from 'react-native';
import {TerminalView, useTerminal} from '@thinpane/terminal';
import {useShortcut, useWindow, useWindowTitle} from 'thinpane';

// In `src/shell.rs`.
const Shell = TurboModuleRegistry.getEnforcing('Shell');

async function run(terminal) {
  let output;
  // It only reads on once that's processed, so that it doesn't pile up.
  while ((output = await Shell.read())) {
    await terminal.write(output);
  }
}

// Links come from programs, and can be to anything.
function openLink(url) {
  if (/^(https?|mailto):/.test(url)) {
    Linking.openURL(url).catch(console.warn);
  }
}

function Terminal() {
  const [title, setTitle] = useState('Terminal');
  const [fontSize, setFontSize] = useState(14);
  const {close} = useWindow();
  const terminal = useTerminal({
    onData: data => Shell.write(data),
    // The shell starts once its size is known.
    onResize: ({columns, rows}) => Shell.resize(columns, rows),
    onTitleChange: title => setTitle(title || 'Terminal'),
  });
  useWindowTitle(title);

  // The terminal gets all other keys.
  const whileTyping = {whileTyping: true};
  useShortcut('Ctrl+=', () => setFontSize(size => Math.min(size + 1, 40)), whileTyping);
  useShortcut('Ctrl+-', () => setFontSize(size => Math.max(size - 1, 6)), whileTyping);
  useShortcut('Ctrl+0', () => setFontSize(14), whileTyping);
  useShortcut('Shift+PageUp', () => terminal.scrollBy(-terminal.rows), whileTyping);
  useShortcut('Shift+PageDown', () => terminal.scrollBy(terminal.rows), whileTyping);

  useEffect(() => {
    run(terminal).then(close, console.error);
  }, [terminal]);

  const isDark = useColorScheme() === 'dark';
  return (
    <View style={[styles.window, isDark && styles.dark]}>
      <TerminalView
        terminal={terminal}
        autoFocus
        fontSize={fontSize}
        onLinkPress={openLink}
        style={styles.terminal}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  // The same as the terminal's.
  window: {flex: 1, padding: 8, backgroundColor: '#ffffff'},
  dark: {backgroundColor: '#0d1117'},
  terminal: {flex: 1},
});

AppRegistry.registerComponent('Terminal', () => Terminal);
