#!/usr/bin/env node
// Makes a new app from `template`, named after its folder:
//   npm create thinpane <folder>

const {spawnSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const TEMPLATE = path.join(__dirname, 'template');
// What the template calls the app.
const PLACEHOLDER = 'my-app';

const USAGE = `Usage:
  npm create thinpane <folder>
    Makes a new app, and installs its packages.
  npm create thinpane <folder> -- --no-install
    Only makes it.`;

function copyTemplate(directory) {
  const name = path.basename(directory);
  // Both npm and Cargo take these.
  if (!/^[a-z][a-z0-9-]*$/.test(name)) {
    throw new Error(
      `\`${name}\` has to start with a lowercase letter, and only have those, digits and dashes`,
    );
  }
  if (fs.existsSync(directory)) {
    throw new Error(`${directory} already exists`);
  }
  fs.cpSync(TEMPLATE, directory, {recursive: true});
  // npm leaves out files with the real name when it publishes a package.
  fs.renameSync(path.join(directory, 'gitignore'), path.join(directory, '.gitignore'));
  for (const file of ['Cargo.toml', 'package.json', 'src/main.rs']) {
    const target = path.join(directory, file);
    fs.writeFileSync(target, fs.readFileSync(target, 'utf8').replaceAll(PLACEHOLDER, name));
  }
}

function install(manager, directory) {
  // On Windows, package managers are scripts, which only a shell runs.
  const options = {cwd: directory, stdio: 'inherit', shell: process.platform === 'win32'};
  const {status, error} = spawnSync(manager, ['install'], options);
  if (status !== 0) {
    throw error ?? new Error(`\`${manager} install\` failed`);
  }
}

function main(args) {
  const [folder, ...others] = args.filter(arg => arg !== '--no-install');
  if (!folder || folder.startsWith('-') || others.length > 0) {
    throw new Error(USAGE);
  }
  // The one that runs this says its name.
  const manager = process.env.npm_config_user_agent?.split('/')[0] ?? 'npm';
  const directory = path.resolve(folder);
  copyTemplate(directory);

  const steps = [`cd ${folder}`];
  if (args.includes('--no-install')) {
    steps.push(`${manager} install`);
  } else {
    install(manager, directory);
  }
  steps.push(`${manager} start`);
  console.log(`\nYour app is ready. To run it:\n\n  ${steps.join('\n  ')}\n
The first time takes minutes, as it compiles React Native.`);
}

try {
  main(process.argv.slice(2));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
