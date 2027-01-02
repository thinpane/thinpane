// Terminals of 200 by 50, and what fills them. All of it is made up, and always the same.

import {useEffect, useState} from 'react';
import {AppRegistry, TextInput, View} from 'react-native';
import {TerminalView, useTerminal} from '@thinpane/terminal';

const COLUMNS = 200;
const ROWS = 50;

let noise = 1;
function random(count) {
  noise = (noise * 48271) % 2147483647;
  return noise % count;
}

const encoder = new TextEncoder();
const letter = () => String.fromCharCode(33 + random(94));
const color = () => `${random(256)};${random(256)};${random(256)}`;

// Screens where each cell changes. `style` comes before each letter, unless they're all the same.
function makeFrames(style, letters) {
  return Array.from({length: 8}, () => {
    let text = '\x1b[H';
    for (let row = 0; row < ROWS; row += 1) {
      text += `\x1b[${row + 1}H`;
      for (let column = 0; column < COLUMNS; column += 1) {
        text += style(column) + (letters ?? letter());
      }
    }
    return encoder.encode(text);
  });
}

function makeLines() {
  let text = '';
  while (text.length < 64 * 1024) {
    const length = 10 + random(100);
    text += `\x1b[3${1 + random(7)}m${Array.from({length}, letter).join('')}\x1b[0m\r\n`;
  }
  return encoder.encode(text);
}

const ignore = () => {};

function Shown({terminal}) {
  return <TerminalView terminal={terminal} autoFocus style={{flex: 1}} />;
}

// All of it changes in each frame.
function Redrawn({style, letters}) {
  const terminal = useTerminal({onData: ignore});
  useEffect(() => {
    const frames = makeFrames(style, letters);
    let count = 0;
    let request;
    const draw = () => {
      terminal.write(frames[count % frames.length]);
      count += 1;
      request = requestAnimationFrame(draw);
    };
    draw();
    return () => cancelAnimationFrame(request);
  }, [terminal, style, letters]);
  return <Shown terminal={terminal} />;
}

// As much as it can take, and how much that was goes to the log. Any key changes the bar's color.
async function flood(terminal) {
  const lines = makeLines();
  let start = Date.now();
  let size = 0;
  while (true) {
    await terminal.write(lines);
    size += lines.length;
    if (Date.now() - start > 1000) {
      console.log(`${Math.round(size / 1e3 / (Date.now() - start))} MB a second`);
      start = Date.now();
      size = 0;
    }
  }
}

function Flooded() {
  const [count, setCount] = useState(0);
  const terminal = useTerminal({onData: () => setCount(count => count + 1)});
  useEffect(() => {
    flood(terminal);
  }, [terminal]);
  return (
    <View style={{flex: 1}}>
      <View style={{height: 20, backgroundColor: count % 2 ? '#ff0000' : '#0000ff'}} />
      <Shown terminal={terminal} />
    </View>
  );
}

// Answers keys like a shell.
function Echo() {
  const terminal = useTerminal({onData: data => terminal.write(data)});
  return <Shown terminal={terminal} />;
}

function Hidden() {
  const terminal = useTerminal({onData: ignore});
  useEffect(() => {
    flood(terminal);
  }, [terminal]);
  return null;
}

AppRegistry.registerComponent('TerminalText', () => {
  const style = column => (column % 10 ? '' : `\x1b[3${1 + random(7)}m`);
  return () => <Redrawn style={style} />;
});
// A rainbow, where each letter has another color than the one before.
AppRegistry.registerComponent('TerminalRainbow', () => {
  let hue = 0;
  const wave = at => Math.round(127 + 127 * Math.sin(at));
  const style = () => {
    hue += 0.03;
    return `\x1b[38;2;${wave(hue)};${wave(hue + 2)};${wave(hue + 4)}m`;
  };
  return () => <Redrawn style={style} />;
});
// How programs show pictures, with two pixels in each cell.
AppRegistry.registerComponent('TerminalPicture', () => {
  const style = () => `\x1b[38;2;${color()};48;2;${color()}m`;
  return () => <Redrawn style={style} letters="▀" />;
});
// The worst there is: no two cells have the same color.
AppRegistry.registerComponent('TerminalNoise', () => {
  const style = () => `\x1b[38;2;${color()};48;2;${color()}m`;
  return () => <Redrawn style={style} />;
});
AppRegistry.registerComponent('TerminalFlood', () => Flooded);
AppRegistry.registerComponent('TerminalEcho', () => Echo);
AppRegistry.registerComponent('TerminalsHidden', () => () => (
  <>
    <Echo />
    <Hidden />
    <Hidden />
    <Hidden />
  </>
));
AppRegistry.registerComponent('Input', () => () => (
  <TextInput autoFocus multiline style={{flex: 1, fontFamily: 'monospace', fontSize: 14}} />
));
