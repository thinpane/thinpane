# @thinpane/terminal

Shows terminals in [Thinpane](https://github.com/thinpane/thinpane) apps. It keeps the screen and its
history, draws them, and turns keys, pastes and the mouse into what programs expect. The app connects
it to a program, which can be on this computer or on another one.

The terminal itself is [Ghostty](https://ghostty.org)'s, which comes with the package. It only works
on Linux so far.

```sh
npm install @thinpane/terminal
```

Then use it:

```tsx
import {TerminalView, useTerminal} from '@thinpane/terminal';

function Shell({socket}) {
  const terminal = useTerminal({
    onData: data => socket.send(data),
    onResize: ({columns, rows}) => socket.send(JSON.stringify({columns, rows})),
  });
  useEffect(() => {
    socket.onmessage = ({data}) => terminal.write(data);
  }, [socket, terminal]);
  return <TerminalView terminal={terminal} autoFocus style={{flex: 1}} />;
}
```

[The docs](https://github.com/thinpane/thinpane/blob/main/website/src/content/docs/docs/terminals.md)
have the rest, and [an example](https://github.com/thinpane/thinpane/tree/main/examples/terminal)
runs the user's shell.

## Ghostty's terminal

`ghostty/build.sh` downloads the source of `libghostty-vt` and builds it for Linux, into `lib`. That's
in the npm package but not in Git. It needs Zig 0.17.1 and bindgen, which apps don't.
