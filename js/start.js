// Runs an app in development mode: Metro gives it its JavaScript, and what
// changes in it while the app runs.
//   node js/start.js <entry> <command that starts the app>...

const {spawn} = require('node:child_process');
const path = require('node:path');
const {loadConfig, runServer} = require('metro');

// Nothing outside of this computer can connect.
const HOST = '127.0.0.1';

// The app keeps this request open. Each byte of the response tells it to reload.
const RELOADS = '/reloads';

async function startMetro(reloads) {
  const root = path.join(__dirname, '..');
  const config = await loadConfig({config: path.join(root, 'metro.config.js')});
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
      unstable_priorityMiddleware: [
        (request, response, next) => {
          if (request.url !== RELOADS) {
            next();
            return;
          }
          response.flushHeaders();
          reloads.add(response);
          response.on('close', () => reloads.delete(response));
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
  const reloads = new Set();
  const port = await startMetro(reloads);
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
        for (const response of reloads) {
          response.write('\n');
        }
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
