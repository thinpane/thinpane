// Bundles an app into one file, and puts its images next to it. It's compiled for
// Hermes, so that the app starts sooner.

const {spawnSync} = require('node:child_process');
const fs = require('node:fs/promises');
const path = require('node:path');
const {runBuild} = require('metro');
const {loadConfig} = require('./metro-config');

// Where React Native looks for an image, relative to the bundle.
function assetPath({httpServerLocation, name, type}, scale) {
  const directory = httpServerLocation.slice(1).replaceAll('../', '_');
  return path.join(directory, `${name}${scale === 1 ? '' : `@${scale}x`}.${type}`);
}

// React Native comes with the compiler for its version of Hermes.
function findCompiler() {
  const reactNative = require.resolve('react-native/package.json');
  const compiler = require.resolve('hermes-compiler/package.json', {paths: [reactNative]});
  const program = {
    darwin: 'osx-bin/hermesc',
    linux: 'linux64-bin/hermesc',
    win32: 'win64-bin/hermesc.exe',
  }[process.platform];
  return path.join(path.dirname(compiler), 'hermesc', program);
}

function compile(code, out) {
  // Lets apps close when their code never ends, and leaves out warnings, as they
  // are about code of libraries too.
  const args = ['-O', '-emit-async-break-check', '-w', '-emit-binary', '-out', out, '-'];
  // What errors call the file.
  const input = `${code}\n//# sourceURL=${path.basename(out)}\n`;
  const {status, error, stderr} = spawnSync(findCompiler(), args, {input});
  if (status !== 0) {
    throw error ?? new Error(`Hermes can't compile the app:\n${stderr}`);
  }
}

// The files of a source map, which has one for each part of the bundle.
function sourcesOf(map) {
  return map.sections ? map.sections.flatMap(({map}) => sourcesOf(map)) : map.sources;
}

// Returns the files that are in it.
async function bundle(root, entry, out) {
  const config = await loadConfig(root);
  await fs.mkdir(path.dirname(out), {recursive: true});
  const {code, map, assets} = await runBuild(config, {entry, platform: 'thinpane', assets: true});
  compile(code, out);
  for (const asset of assets) {
    for (const [index, scale] of asset.scales.entries()) {
      const destination = path.join(path.dirname(out), assetPath(asset, scale));
      await fs.mkdir(path.dirname(destination), {recursive: true});
      await fs.copyFile(asset.files[index], destination);
    }
  }
  return sourcesOf(JSON.parse(map)).concat(assets.flatMap(({files}) => files));
}

module.exports = {bundle};
