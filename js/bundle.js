// Bundles an app into one file, and puts its images next to it:
//   node js/bundle.js <entry> <output>

const fs = require('node:fs/promises');
const path = require('node:path');
const {loadConfig, runBuild} = require('metro');

// Where React Native looks for an image, relative to the bundle.
function assetPath({httpServerLocation, name, type}, scale) {
  const directory = httpServerLocation.slice(1).replaceAll('../', '_');
  return path.join(directory, `${name}${scale === 1 ? '' : `@${scale}x`}.${type}`);
}

async function main([entry, out]) {
  if (!entry || !out) {
    throw new Error('Usage: node js/bundle.js <entry> <output>');
  }
  const root = path.join(__dirname, '..');
  const config = await loadConfig({config: path.join(root, 'metro.config.js')});
  await fs.mkdir(path.dirname(out), {recursive: true});
  const {assets} = await runBuild(config, {entry, out, platform: 'thinpane', assets: true});
  for (const asset of assets) {
    for (const [index, scale] of asset.scales.entries()) {
      const destination = path.join(path.dirname(out), assetPath(asset, scale));
      await fs.mkdir(path.dirname(destination), {recursive: true});
      await fs.copyFile(asset.files[index], destination);
    }
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exitCode = 1;
});
