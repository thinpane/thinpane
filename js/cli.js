#!/usr/bin/env node
// The `thinpane` command, for the app in the current folder.

const {bundle} = require('./bundle');
const {start} = require('./start');

const USAGE = `Usage:
  thinpane bundle <entry> <output>
    Bundles an app into one file, with its images next to it.
  thinpane start <entry> <command that starts the app>...
    Runs an app in development mode, where it follows edits.`;

async function main([name, entry, ...rest]) {
  const command = {bundle, start}[name];
  if (!command || !entry || rest.length === 0) {
    console.error(USAGE);
    process.exitCode = 1;
    return;
  }
  await command(process.cwd(), entry, ...rest);
}

main(process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exit(1);
});
