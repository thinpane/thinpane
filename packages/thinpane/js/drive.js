// Uses an app in an invisible window, which is a program in Rust.

const {spawnSync} = require('node:child_process');
const path = require('node:path');
const {UserError} = require('./user-error');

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
    throw new UserError('Apps can only be driven on Linux.');
  }
  // Next to what the app is built into, so that it's only compiled once.
  const target = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');
  const build = ['build', '--quiet', '--manifest-path', MANIFEST, '--target-dir', target];
  // The standard input is only for the program, as it may be a script.
  run('cargo', build, {cwd: root, stdio: ['ignore', 'inherit', 'inherit']});
  // It starts the app with `thinpane` too.
  const thinpane = [process.execPath, path.join(__dirname, 'cli.js')];
  const log = path.join(target, 'thinpane-drive.log');
  const program = path.join(target, 'debug', NAME);
  run(program, [log, ...thinpane, ...args], {cwd: root, stdio: 'inherit'});
}

module.exports = {drive};
