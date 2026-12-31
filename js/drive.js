// Uses an app in an invisible window, which is a program in Rust.

const {spawnSync} = require('node:child_process');
const path = require('node:path');

const MANIFEST = path.join(__dirname, 'driver/Cargo.toml');
const NAME = 'thinpane-driver';

// Ends this process if it fails.
function run(command, args, options) {
  const {status, error} = spawnSync(command, args, options);
  if (error) {
    throw error;
  }
  if (status !== 0) {
    process.exit(status ?? 1);
  }
}

function drive(root, args) {
  if (process.platform !== 'linux') {
    throw new Error('Apps can only be driven on Linux.');
  }
  const end = args.indexOf('--');
  const options = end < 0 ? args : args.slice(0, end);
  const command = end < 0 ? [process.execPath, path.join(__dirname, 'cli.js'), 'start'] : args.slice(end + 1);

  // Next to what the app is built into, so that it's only compiled once.
  const target = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');
  const build = ['build', '--quiet', '--manifest-path', MANIFEST, '--target-dir', target];
  // The script is only for the program.
  run('cargo', build, {cwd: root, stdio: ['ignore', 'inherit', 'inherit']});
  run(path.join(target, 'debug', NAME), [...options, '--', ...command], {cwd: root, stdio: 'inherit'});
}

module.exports = {drive};
