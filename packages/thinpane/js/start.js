// Runs an app in development mode: Metro gives it its JavaScript, and what
// changes in it while the app runs.

const {spawn} = require('node:child_process');
const path = require('node:path');
const {json} = require('node:stream/consumers');
const {
  unstable_prepareDebuggerShell: prepareDevTools,
  unstable_spawnDebuggerShellWithArgs: spawnDevTools,
} = require('@react-native/debugger-shell');
const {createDevMiddleware} = require('@react-native/dev-middleware');
const {default: launchEditor} = require('launch-editor');
const {runServer} = require('metro');
const {findCodeRoot, loadConfig} = require('./metro-config');

// Nothing outside of this computer can connect.
const HOST = '127.0.0.1';

// The app keeps this request open. Each byte of the response is a message.
const MESSAGES = '/messages';
const RELOAD = 'r';
const EDITED = 'e';

// What Metro only shows to those who watch it.
const DECORATION = [
  'initialize_started',
  'dep_graph_loading',
  'bundle_build_started',
  'bundle_transform_progressed',
  'bundle_build_done',
];

// React Native asks for this when a file in an error is clicked.
const FILES = '/open-stack-frame';

function isInside(root, file) {
  const fromRoot = path.relative(root, file);
  return !fromRoot.startsWith('..') && !path.isAbsolute(fromRoot);
}

function openInEditor(file, line) {
  // It would use these if no editor runs, but they're mostly for terminals, and this one
  // is taken.
  delete process.env.EDITOR;
  delete process.env.VISUAL;
  launchEditor(`${file}:${line}`, process.env.REACT_EDITOR, () =>
    console.log('Set REACT_EDITOR to the command that starts your editor, like `code`.\n'),
  );
}

async function openFile(codeRoot, request, response) {
  // Any website can send requests here too, but not in JSON.
  if (request.headers['content-type'] !== 'application/json') {
    response.writeHead(403).end();
    return;
  }
  const {file, lineNumber} = await json(request);
  if (isInside(codeRoot, file)) {
    openInEditor(file, lineNumber);
  } else {
    console.log(`${file} isn't opened, as it's outside of ${codeRoot}.\n`);
  }
  response.end();
}

function send(apps, message) {
  for (const response of apps) {
    response.write(message);
  }
}

// React Native DevTools, which are an app of their own. By default, they'd be downloaded
// even if they're never opened.
const devTools = {
  async launchDebuggerShell(url, windowKey) {
    console.log('Opening React Native DevTools. The first time, they are downloaded...\n');
    const {code, verboseInfo} = await prepareDevTools();
    if (code !== 'success') {
      throw new Error(verboseInfo ?? code);
    }
    await spawnDevTools([`--frontendUrl=${url}`, `--windowKey=${windowKey}`], {silent: true});
  },
};

// Connects the app with DevTools.
function createDebugger(port) {
  return createDevMiddleware({
    serverBaseUrl: `http://${HOST}:${port}`,
    logger: {info() {}, warn: console.warn, error: console.error},
    unstable_toolLauncher: devTools,
  });
}

async function startMetro(root, apps) {
  const config = await loadConfig(root);
  const codeRoot = findCodeRoot(root);
  let middleware;
  const websocketEndpoints = {};
  const {httpServer} = await runServer(
    {
      ...config,
      // The app prints its messages itself, and what's wrong with its files too.
      reporter: {
        update(event) {
          // The debugger has to know the port, and comes before the first connection.
          if (event.type === 'server_listening') {
            const debug = createDebugger(event.port);
            middleware = debug.middleware;
            Object.assign(websocketEndpoints, debug.websocketEndpoints);
          }
          const isWatched = process.stdout.isTTY || !DECORATION.includes(event.type);
          if (isWatched && event.type !== 'bundling_error') {
            config.reporter.update(event);
          }
        },
      },
      // Any port that's free.
      server: {...config.server, forwardClientLogs: false, port: 0},
    },
    {
      host: HOST,
      websocketEndpoints,
      unstable_extraMiddleware: [(...args) => middleware(...args)],
      // Fast Refresh does the rest, but only once the app runs.
      unstable_onServerCreated: server =>
        server
          .getBundler()
          .getBundler()
          .getWatcher()
          .on('change', () => send(apps, EDITED)),
      unstable_priorityMiddleware: [
        (request, response, next) => {
          if (request.url === MESSAGES) {
            response.flushHeaders();
            apps.add(response);
            response.on('close', () => apps.delete(response));
          } else if (request.url === FILES) {
            openFile(codeRoot, request, response).catch(next);
          } else {
            next();
          }
        },
      ],
    },
  );
  return httpServer.address().port;
}

function listenForKeys(onKey) {
  process.stdin.setRawMode(true);
  process.stdin.setEncoding('utf8');
  process.stdin.on('data', onKey);
}

async function start(root, entry, [command, ...args]) {
  const apps = new Set();
  const port = await startMetro(root, apps);
  const bundle = entry.replace(/\.[^./]+$/, '.bundle');
  const url = `http://${HOST}:${port}/${bundle}?platform=thinpane&dev=true&minify=false`;

  // The keys are for this script.
  const hasKeys = process.stdin.isTTY;
  const app = spawn(command, args, {
    stdio: [hasKeys ? 'ignore' : 'inherit', 'inherit', 'inherit'],
    env: {
      ...process.env,
      THINPANE_DEV_URL: url,
      // React Native's C++ warns each time an app starts and ends.
      GLOG_minloglevel: '2',
    },
  });
  app.on('error', error => {
    console.error(error);
    process.exit(1);
  });
  app.on('exit', code => process.exit(code ?? 1));

  if (hasKeys) {
    console.log('Press r to reload the app, j to debug it, or q to quit.\n');
    listenForKeys(key => {
      if (key === 'r') {
        send(apps, RELOAD);
      } else if (key === 'j') {
        // It says what's wrong itself.
        fetch(new URL('/open-debugger', url), {method: 'POST'}).catch(console.error);
      } else if (key === 'q' || key === '\u0003') {
        // Ctrl+C is a key like any other here.
        app.removeAllListeners('exit');
        app.on('exit', () => process.exit(0));
        app.kill();
      }
    });
  }
}

module.exports = {start};
