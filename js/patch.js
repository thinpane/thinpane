// Makes our versions of the JavaScript files that `patches` changes, in `patched`. Metro uses
// them instead of the packages' own, which stay as they are. The C++ is patched by its build.
//
// It runs with `pnpm install`, and before the package is published.

const fs = require('node:fs');
const path = require('node:path');
const {applyPatch, parsePatch} = require('diff');

const PATCHES = path.join(__dirname, '../patches');
const OUTPUT = path.join(__dirname, 'patched');

const reactNative = path.dirname(require.resolve('react-native/package.json'));
const packages = {
  'react-native': reactNative,
  'virtualized-lists': path.dirname(
    require.resolve('@react-native/virtualized-lists/package.json', {paths: [reactNative]}),
  ),
};

fs.rmSync(OUTPUT, {recursive: true, force: true});
for (const [name, directory] of Object.entries(packages)) {
  const patch = fs.readFileSync(path.join(PATCHES, `${name}.patch`), 'utf8');
  for (const change of parsePatch(patch)) {
    const file = change.oldFileName.replace(/^a\//, '');
    if (!file.endsWith('.js')) {
      continue;
    }
    const patched = applyPatch(fs.readFileSync(path.join(directory, file), 'utf8'), change);
    if (patched === false) {
      throw new Error(`patches/${name}.patch doesn't fit ${file} any more`);
    }
    const output = path.join(OUTPUT, name, file);
    fs.mkdirSync(path.dirname(output), {recursive: true});
    fs.writeFileSync(output, patched);
  }
}
