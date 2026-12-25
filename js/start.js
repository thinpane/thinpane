// Runs an app in development mode: Metro gives it its JavaScript, and what
// changes in it while the app runs.
//   node js/start.js <entry> <command that starts the app>...

const {spawn} = require('node:child_process');
const path = require('node:path');
const {json} = require('node:stream/consumers');
const {default: launchEditor} = require('launch-editor');
const {loadConfig, runServer} = require('metro');

const ROOT = path.join(__dirname, '..');

// Nothing outside of this computer can connect.
const HOST = '127.0.0.1';

// The app keeps this request open. Each byte of the response is a message.
const MESSAGES = '/messages';
const RELOAD = 'r';
const EDITED = 'e';

// React Native asks for this when a file in an error is clicked.
const FILES = '/open-stack-frame';

function isInProject(file) {
  const fromRoot = path.relative(ROOT, file);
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

async function openFile(request, response) {
  // Any website can send requests here too, but not in JSON.
  if (request.headers['content-type'] !== 'application/json') {
    response.writeHead(403).end();
    return;
  }
  const {file, lineNumber} = await json(request);
  if (isInProject(file)) {
    openInEditor(file, lineNumber);
  }
  response.end();
}

function send(apps, message) {
  for (const response of apps) {
    response.write(message);
  }
}

async function startMetro(apps) {
  const config = await loadConfig({config: path.join(ROOT, 'metro.config.js')});
  const {httpServer} = await runServer(
    {
      ...config,
      // The app prints its messages itself, and what's wrong with its files too.
      reporter: {
        update(event) {
          if (event.type !== 'bundling_error') {
            config.reporter.update(event);
          }
        },
      },
      // Any port that's free.
      server: {...config.server, forwardClientLogs: false, port: 0},
    },
    {
      host: HOST,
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
            openFile(request, response).catch(next);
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

async function main([entry, command, ...args]) {
  if (!entry || !command) {
    throw new Error('Usage: node js/start.js <entry> <command that starts the app>...');
  }
  const apps = new Set();
  const port = await startMetro(apps);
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
    console.log('Press r to reload the app, or q to quit.\n');
    listenForKeys(key => {
      if (key === 'r') {
        send(apps, RELOAD);
      } else if (key === 'q' || key === '\u0003') {
        // Ctrl+C is a key like any other here.
        app.removeAllListeners('exit');
        app.on('exit', () => process.exit(0));
        app.kill();
      }
    });
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exit(1);
});
