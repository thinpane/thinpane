#!/usr/bin/env node
// The `thinpane` command, for the app in the current folder.

const path = require('node:path');
const {bundle} = require('./bundle');
const {start} = require('./start');

const USAGE = `Usage:
  thinpane start [<entry> [<command that starts the app>...]]
    Runs the app in development mode, where it follows edits. The command is
    \`cargo run\` by default.
  thinpane bundle <output> [<entry>]
    Bundles the app into one file, with its images next to it.

The entry is \`main\` in package.json by default.`;

async function main([name, ...args]) {
  const root = process.cwd();
  const mainEntry = () => require(path.join(root, 'package.json')).main ?? 'index.js';
  if (name === 'start') {
    const [entry = mainEntry(), ...command] = args;
    await start(root, entry, command.length > 0 ? command : ['cargo', 'run']);
  } else if (name === 'bundle' && args.length > 0) {
    const [output, entry = mainEntry()] = args;
    await bundle(root, entry, output);
  } else {
    console.error(USAGE);
    process.exitCode = 1;
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exit(1);
});
