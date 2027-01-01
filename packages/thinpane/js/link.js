// Adds the Rust parts of an app's packages to it. It makes a crate with all of them, which the
// app's own depends on, so that it doesn't change when packages come and go.

const fs = require('node:fs');
const path = require('node:path');
const {UserError} = require('./user-error');

const FOLDER = '.thinpane';
const HEADER = 'Made by `thinpane link`, from the `dependencies` in package.json.';

const readJson = file => JSON.parse(fs.readFileSync(file, 'utf8'));

// Not with `require.resolve`, as packages can hide their package.json from it. Links aren't
// followed, so that Cargo sees the same path as in the app's own Cargo.toml.
function findPackage(root, name) {
  for (let folder = root; ; folder = path.dirname(folder)) {
    const found = path.join(folder, 'node_modules', name);
    if (fs.existsSync(path.join(found, 'package.json'))) {
      return found;
    }
    if (folder === path.dirname(folder)) {
      throw new UserError(
        `\`${name}\` is in package.json, but it isn't installed. ` +
          "Install the app's packages first, like with `npm install`.",
      );
    }
  }
}

// Those with a Rust part have the name of its crate in their package.json:
//   "thinpane": {"crate": "some-crate"}
function findCrates(root) {
  const {dependencies = {}} = readJson(path.join(root, 'package.json'));
  return Object.keys(dependencies).flatMap(name => {
    const folder = findPackage(root, name);
    const crate = readJson(path.join(folder, 'package.json')).thinpane?.crate;
    return crate ? [{name, crate, folder}] : [];
  });
}

function manifest(crates, folder) {
  const dependencies = crates.map(({crate, folder: from}) => {
    const relative = path.relative(folder, from).replaceAll(path.sep, '/');
    return `${crate} = { path = ${JSON.stringify(relative)} }\n`;
  });
  return `# ${HEADER}

[package]
name = "thinpane-packages"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
# The one of the \`thinpane\` package. See \`cargo/config.toml\` there.
thinpane-native = "*"
${dependencies.join('')}`;
}

function source(crates) {
  const packages = crates.map(({crate}) => `    ${crate.replaceAll('-', '_')}::native,\n`);
  const list = packages.length > 0 ? `\n${packages.join('')}` : '';
  return `//! ${HEADER}

use thinpane_native::Native;

const PACKAGES: &[fn() -> Native] = &[${list}];

/// What's in the app's packages, for \`App::native\`.
pub fn native() -> Native {
    PACKAGES.iter().map(|make| make()).collect()
}
`;
}

// Cargo builds again what was written, even if it's the same.
function write(file, content) {
  if (!fs.existsSync(file) || fs.readFileSync(file, 'utf8') !== content) {
    fs.mkdirSync(path.dirname(file), {recursive: true});
    fs.writeFileSync(file, content);
  }
}

// Returns the names of the packages.
function link(root) {
  const crates = findCrates(root);
  const folder = path.join(root, FOLDER, 'packages');
  write(path.join(root, FOLDER, '.gitignore'), '*\n');
  write(path.join(folder, 'Cargo.toml'), manifest(crates, folder));
  write(path.join(folder, 'src/lib.rs'), source(crates));
  return crates.map(({name}) => name);
}

module.exports = {link};
