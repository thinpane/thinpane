#!/usr/bin/env node
// The `thinpane` command, for the app in the current folder.

const path = require('node:path');
const {bundle} = require('./bundle');
const {drive} = require('./drive');
const {start} = require('./start');

const USAGE = `Usage:
  thinpane start [<entry> [<command that starts the app>...]]
    Runs the app in development mode, where it follows edits. The command is
    \`cargo run\` by default.
  thinpane bundle <output> [<entry>]
    Bundles the app into one file, with its images next to it.
  thinpane drive [--size <width>x<height>] [--timeout <seconds>] [-- <command>...]
    Uses the app in an invisible window, as a script on the standard input says. Each line
    is one of these, and the first that fails ends it. Only on Linux. The command that
    starts the app is \`thinpane start\` by default.
      elements                          prints what's in the windows
      click button "Send"               by what elements prints, or some of it: "Send"
      type field "Message" "Hello"      or type "Hello" into what has the keyboard
      key ctrl+enter
      scroll list "Chats" 3             by clicks of the wheel, or -3 for up
      wait text containing "Sent"       waits until there is any
      gone button "Send" #2             waits until there is none
      screenshot out.png                of the window that has the keyboard

The entry is \`main\` in package.json by default.`;

async function main([name, ...args]) {
  const root = process.cwd();
  const mainEntry = () => require(path.join(root, 'package.json')).main ?? 'index.js';
  const isHelp = argument => argument === '--help' || argument === '-h';
  if (isHelp(name) || (name === 'drive' && isHelp(args[0]))) {
    console.log(USAGE);
  } else if (name === 'start') {
    const [entry = mainEntry(), ...command] = args;
    await start(root, entry, command.length > 0 ? command : ['cargo', 'run']);
  } else if (name === 'bundle' && args.length > 0) {
    const [output, entry = mainEntry()] = args;
    await bundle(root, entry, output);
  } else if (name === 'drive') {
    drive(root, args);
  } else {
    console.error(USAGE);
    process.exitCode = 1;
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exit(1);
});
