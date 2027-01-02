import {TerminalView, useTerminal} from '@thinpane/terminal';
import {useEffect, useRef, useState} from 'react';
import {AppRegistry, Pressable, Text, TextInput, View} from 'react-native';
import {useShortcut} from 'thinpane';

const decoder = new TextDecoder();

// Shows what each test needs below a terminal: what programs got, without the codes of letters
// that can't be seen, and how large it is.
function Tested({start = '', onInput, height = 200, options, children, ...props}) {
  const [got, setGot] = useState('');
  const [size, setSize] = useState('');
  const terminal = useTerminal({
    onData: (data, info) => {
      const text = decoder.decode(data);
      setGot(got => got + text);
      onInput?.(terminal, text, info);
    },
    onResize: ({columns, rows}) => setSize(`${columns} by ${rows}`),
    ...options,
  });
  useEffect(() => {
    terminal.write(start);
  }, [terminal, start]);
  return (
    <View style={{flex: 1}}>
      <TerminalView
        terminal={terminal}
        autoFocus
        fontSize={15}
        aria-label="Shell"
        style={{height}}
        {...props}
      />
      <Text>{`got ${JSON.stringify(got)}`}</Text>
      <Text>{size}</Text>
      <Pressable role="button" onPress={() => setGot('')}>
        <Text>Forget</Text>
      </Pressable>
      {children?.(terminal)}
    </View>
  );
}

// Shows letters as they're typed, like a shell.
function echo(terminal, text) {
  terminal.write(text.replaceAll('\r', '\r\n$ '));
}

AppRegistry.registerComponent('Terminal', () => () => {
  const [kept, setKept] = useState(0);
  useShortcut('Ctrl+=', () => setKept(kept => kept + 1), {whileTyping: true});
  useShortcut('Ctrl+B', () => setKept(kept => kept + 1));
  return (
    <Tested start="$ " onInput={echo}>
      {() => (
        <>
          <Text>{`kept ${kept}`}</Text>
          <TextInput aria-label="Other" />
        </>
      )}
    </Tested>
  );
});

const LINES = Array.from({length: 100}, (_, index) => `line ${index + 1}`).join('\r\n');

function ScrollsWithKeys({terminal}) {
  const options = {whileTyping: true};
  useShortcut('Shift+PageUp', () => terminal.scrollBy(-terminal.rows), options);
  useShortcut('Shift+PageDown', () => terminal.scrollBy(terminal.rows), options);
  return null;
}

AppRegistry.registerComponent('TerminalHistory', () => () => {
  const count = useRef(100);
  return (
    <Tested start={LINES}>
      {terminal => (
        <Pressable
          role="button"
          focusable={false}
          onPress={() => {
            count.current += 1;
            terminal.write(`\r\nline ${count.current}`);
          }}>
          <ScrollsWithKeys terminal={terminal} />
          <Text>More</Text>
        </Pressable>
      )}
    </Tested>
  );
});

// A program that takes the whole screen and the mouse until `q`. It asks for its size again after
// each key, and where the cursor is.
function useWholeScreen(terminal, text) {
  if (text === 'q') {
    terminal.write('\x1b[?1049l\x1b[?1002l\x1b[?1006l\x1b[?2004l\x1b[?1004l');
  } else if (text === 's') {
    terminal.write(
      '\x1b[?1049h\x1b[?1002h\x1b[?1006h\x1b[?2004h\x1b[2J\x1b[1;1H┌ editor ┐\x1b[3;5Hmiddle',
    );
  } else if (text === '?') {
    terminal.write('\x1b[6n\x1b[18t\x1b[c');
  }
}

AppRegistry.registerComponent('TerminalProgram', () => () => {
  const [height, setHeight] = useState(200);
  return (
    <Tested start={'before\r\n'} onInput={useWholeScreen} height={height}>
      {() => (
        <Pressable role="button" focusable={false} onPress={() => setHeight(100)}>
          <Text>Shrink</Text>
        </Pressable>
      )}
    </Tested>
  );
});

// The same program, where another viewer can have less space.
AppRegistry.registerComponent('TerminalLimit', () => () => {
  const [height, setHeight] = useState(200);
  const [sizes, setSizes] = useState([]);
  const [size, setSize] = useState('');
  const [answers, setAnswers] = useState('');
  const limit = async (terminal, max) => {
    terminal.setMaxSize(max);
    await terminal.write('');
    setSize(`${terminal.columns} by ${terminal.rows}`);
  };
  const button = (name, onPress) => (
    <Pressable role="button" focusable={false} onPress={onPress}>
      <Text>{name}</Text>
    </Pressable>
  );
  return (
    <Tested
      height={height}
      options={{onResize: ({columns, rows}) => setSizes(all => [...all, `${columns} by ${rows}`])}}
      onInput={(terminal, text, {isAnswer}) => {
        if (isAnswer) {
          setAnswers(answers => answers + text);
        } else {
          useWholeScreen(terminal, text);
        }
      }}>
      {terminal => (
        <>
          <Text>{`fits ${sizes.join(', ')}`}</Text>
          <Text>{`has ${size}`}</Text>
          <Text>{`answers ${JSON.stringify(answers)}`}</Text>
          {button('Limit', () => limit(terminal, {columns: 20, rows: 5}))}
          {button('No limit', () => limit(terminal, null))}
          {button('Lower', () => setHeight(150))}
        </>
      )}
    </Tested>
  );
});

AppRegistry.registerComponent('TerminalLinks', () => () => {
  const [opened, setOpened] = useState('nothing');
  return (
    <Tested
      start={'\x1b]8;;https://example.org/a\x1b\\marked\x1b]8;;\x1b\\\r\nsee https://example.org/b.'}
      onLinkPress={setOpened}>
      {() => <Text>{`opened ${opened}`}</Text>}
    </Tested>
  );
});

AppRegistry.registerComponent('TerminalCopies', () => () => {
  const [isAllowed, setIsAllowed] = useState(false);
  // "from a program", and then it asks for what was copied.
  const start = '\x1b]52;c;ZnJvbSBhIHByb2dyYW0=\x07\x1b]52;c;?\x07';
  return (
    <>
      <Pressable role="button" onPress={() => setIsAllowed(true)}>
        <Text>Allow</Text>
      </Pressable>
      <Tested key={isAllowed} start={start} options={{allowClipboardWrite: isAllowed}} />
    </>
  );
});

const LOOK = [
  '\x1b[1mbold\x1b[0m \x1b[3mitalic\x1b[0m \x1b[2mdim\x1b[0m \x1b[9mstruck\x1b[0m \x1b[7minverse\x1b[0m',
  '\x1b[4mone\x1b[0m \x1b[4:2mtwo\x1b[0m \x1b[4:3;58;5;1mcurly\x1b[0m \x1b[4:4mdots\x1b[0m \x1b[4:5mdashes\x1b[0m',
  '\x1b[41m red \x1b[104m blue \x1b[0m \x1b[32mgreen\x1b[0m \x1b[38;5;208mor\x1b[38;2;200;0;200mange\x1b[0m e\u0301a\u0308',
  '┌──┬──┐ ╔══╦══╗ ╭──╮ ┏━━┳━━┓ █▓▒░',
  '│  │  │ ║  ║  ║ │  │ ┃  ┃  ┃ ▁▂▃▄▅▆▇█',
  '├──┼──┤ ╠══╬══╣ │  │ ┣━━╋━━┫ ▏▎▍▌▋▊▉█',
  '└──┴──┘ ╚══╩══╝ ╰──╯ ┗━━┻━━┛ ▖▗▘▙▚▛▜▝▞▟',
  '\x1b[3 qend',
].join('\r\n');

const DARK = {
  text: '#dddddd',
  background: '#102030',
  cursor: '#ff8800',
  palette: [undefined, '#ff6666', '#66ff66'],
};

// The second one is dark after it has been shown in light, with a block as its cursor.
AppRegistry.registerComponent('TerminalLook', () => () => {
  const [colors, setColors] = useState();
  const first = useTerminal({onData: () => {}});
  const second = useTerminal({onData: () => {}});
  useEffect(() => {
    first.write(LOOK);
    second.write(LOOK.replace('\x1b[3 q', '')).then(() => setColors(DARK));
  }, [first, second]);
  return (
    <>
      <TerminalView terminal={first} style={{flex: 1}} />
      <TerminalView terminal={second} autoFocus colors={colors} style={{flex: 1}} />
    </>
  );
});

// Each cell has two pixels of a picture, one above the other, and no neighbors have the same color.
const PIXELS = ['255;0;0', '0;255;0', '0;0;255'];
const PICTURE = Array.from({length: 10}, (_, row) =>
  Array.from({length: 30}, (_, column) => {
    const [top, bottom] = [0, 1].map(half => PIXELS[(column + 2 * row + half) % 3]);
    return `\x1b[38;2;${top};48;2;${bottom}m▀`;
  }).join(''),
).join('\r\n');

AppRegistry.registerComponent('TerminalPicture', () => () => <Tested start={PICTURE} />);
