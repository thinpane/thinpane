// Runs in the container: builds the program, and makes an AppImage of it and the files that
// `package.js` has put in a folder.

const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const licenses = require('../licenses');

// What systems with a desktop have themselves, in versions that fit the rest of them.
const SYSTEM_LIBRARIES = [
  'ld-linux-x86-64.so.2',
  'libc.so.6',
  'libdl.so.2',
  'libfontconfig.so.1',
  'libfreetype.so.6',
  'libgcc_s.so.1',
  'libm.so.6',
  'libpthread.so.0',
  'librt.so.1',
  'libstdc++.so.6',
];
const LIBRARIES = '/usr/lib/x86_64-linux-gnu';
const RUNTIME = '/opt/runtime';

function run(command, args) {
  return execFileSync(command, args, {
    encoding: 'utf8',
    maxBuffer: Infinity,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
}

// Returns where the program is, and where the build scripts of packages have put files.
function buildProgram(root) {
  const printed = run('cargo', ['build', '--release', '--message-format=json-render-diagnostics']);
  const manifest = path.join(root, 'Cargo.toml');
  const messages = printed
    .split('\n')
    .filter(line => line.startsWith('{'))
    .map(line => JSON.parse(line));
  const programs = messages
    .filter(({executable, manifest_path}) => executable && manifest_path === manifest)
    .map(({executable}) => executable);
  if (programs.length !== 1) {
    throw new Error(`The app has to be one program, but Cargo made ${programs.length}`);
  }
  const outputs = new Map(
    messages
      .filter(({reason}) => reason === 'build-script-executed')
      // Like `registry+https://…#name@version`, or only the version if the folder has the name.
      .map(({package_id: id, out_dir: folder}) => [id.match(/([^/#@]+)(#|@)[^#@]*$/)[1], folder]),
  );
  return {built: programs[0], outputs};
}

// Copies the libraries a file needs next to each other, and those that they need. Returns where
// they come from.
function addLibraries(file, folder) {
  const needed = run('patchelf', ['--print-needed', file]).split('\n').filter(Boolean);
  const added = [];
  for (const name of needed) {
    const library = path.join(folder, name);
    if (SYSTEM_LIBRARIES.includes(name) || fs.existsSync(library)) {
      continue;
    }
    const original = path.join(LIBRARIES, name);
    fs.copyFileSync(original, library);
    run('patchelf', ['--set-rpath', '$ORIGIN', library]);
    added.push(original, ...addLibraries(library, folder));
  }
  return added;
}

function main([root, folder, desktop, bundledList, output]) {
  const {built, outputs} = buildProgram(root);
  const name = path.basename(built);
  const program = path.join(folder, 'usr/bin', name);
  fs.copyFileSync(built, program);
  fs.appendFileSync(desktop, `Exec=${name}\n`);
  const libraries = path.join(folder, 'usr/lib');
  fs.mkdirSync(libraries);
  const added = addLibraries(program, libraries);
  run('patchelf', ['--set-rpath', '$ORIGIN/../lib', program]);

  const metadata = run('cargo', [
    'metadata',
    '--format-version=1',
    '--filter-platform=x86_64-unknown-linux-gnu',
  ]);
  licenses.writeLicenses(path.join(folder, 'usr/bin/licenses.txt'), [
    ...licenses.ofNpm(JSON.parse(fs.readFileSync(bundledList, 'utf8'))),
    ...licenses.ofCargo(JSON.parse(metadata), path.join(root, 'Cargo.toml')),
    ...licenses.ofCpp(outputs),
    licenses.ofRust(),
    ...licenses.ofDebian(added),
  ]);

  // What the runtime starts.
  fs.symlinkSync(`usr/bin/${name}`, path.join(folder, 'AppRun'));

  const files = `${folder}.squashfs`;
  const compression = ['-comp', 'zstd', '-Xcompression-level', '19'];
  const options = ['-root-owned', '-noappend', '-quiet', '-no-progress'];
  run('mksquashfs', [folder, files, ...options, ...compression]);
  fs.copyFileSync(RUNTIME, output);
  fs.appendFileSync(output, fs.readFileSync(files));
  fs.chmodSync(output, 0o755);
  fs.rmSync(files);
}

main(process.argv.slice(2));
