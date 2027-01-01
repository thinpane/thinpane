#!/usr/bin/env node
// The `thinpane` command, for the app in the current folder.

const path = require('node:path');
const {bundle} = require('./bundle');
const {drive} = require('./drive');
const {link} = require('./link');
const {makePackage} = require('./package');
const {start} = require('./start');
const {UserError} = require('./user-error');

const USAGE = `Usage:
  thinpane start [<entry> [<command that starts the app>...]]
    Runs the app in development mode, where it follows edits. The command is
    \`cargo run\` by default.
  thinpane bundle <output> [<entry>]
    Bundles the app into one file, with its images next to it.
  thinpane package [<entry>]
    Makes an AppImage of the app, which is one file for people to download and open. It's
    built in a container, so it needs Podman or Docker. Only on Linux.
  thinpane link
    Adds the Rust parts of the packages in package.json to the app, and prints which have one.
    \`start\`, \`bundle\` and \`package\` do it too, so it's only for when Cargo runs without them.
  thinpane drive start [--size <width>x<height>] [--files <folder>] [--env <name>=<value>]...
                       [-- <command>...]
    Opens the app in an invisible window, prints what's in it and keeps it open. It's
    started with \`thinpane start\`, so it follows edits, or it's the built app after \`--\`.
    It has no files of earlier times and an empty HOME, removed when it closes unless
    they're given a folder. Variables are only for the app, not for what builds it.
    Only on Linux.
  thinpane drive [--timeout <seconds>] '<line>'...
    Uses the open app as each line says, or else those on the standard input. The first that
    fails ends it, but the app stays open.
      elements                          prints what's in the windows
      elements list "Chats"             or only some of it
      click button "Send"               by what elements prints, or some of it: "Send"
      right-click field "Message"
      hover button "Send"               and leaves the mouse there
      drag "Edge" by 50 0               to the right and down
      drag "a.txt" to list "Files"
      type field "Message" "Hello"      or type "Hello" into what has the keyboard
      key ctrl+enter
      scroll list "Chats" 3             by clicks of the wheel, or -3 for up
      wait text containing "Sent"       waits until there is any
      gone button "Send" #2             waits until there is none
      pause 1                           for what only a screenshot shows, like late tooltips
      screenshot out.png                of the window that has the keyboard
  thinpane drive stop
    Closes the app. It also closes after 30 minutes without use.

The entry is \`main\` in package.json by default.`;

async function main([name, ...args]) {
  const root = process.cwd();
  const mainEntry = () => require(path.join(root, 'package.json')).main ?? 'index.js';
  const isHelp = argument => argument === '--help' || argument === '-h';
  if (isHelp(name) || (name === 'drive' && args.slice(0, 2).some(isHelp))) {
    console.log(USAGE);
  } else if (name === 'start') {
    const [entry = mainEntry(), ...command] = args;
    link(root);
    await start(root, entry, command.length > 0 ? command : ['cargo', 'run']);
  } else if (name === 'bundle' && args.length > 0) {
    const [output, entry = mainEntry()] = args;
    link(root);
    await bundle(root, entry, output);
  } else if (name === 'package') {
    const [entry = mainEntry()] = args;
    link(root);
    await makePackage(root, entry);
  } else if (name === 'link') {
    const names = link(root);
    const count = `${names.length} ${names.length === 1 ? 'package' : 'packages'}`;
    console.log(
      names.length > 0
        ? `Linked ${count}: ${names.join(', ')}`
        : 'None of the `dependencies` in package.json have a Rust part',
    );
  } else if (name === 'drive') {
    drive(root, args);
  } else {
    console.error(USAGE);
    process.exitCode = 1;
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(error instanceof UserError ? error.message : error);
  process.exit(1);
});
