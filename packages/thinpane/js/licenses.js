// Writes the licenses of everything that's in an app to a file, as most of them ask for.

const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const TEXTS = path.join(__dirname, 'licenses');
const STANDARD = ['MIT', 'Apache-2.0', 'BSD-3-Clause'];

const read = file => fs.readFileSync(file, 'utf8');

function licenseFiles(folder) {
  return fs
    .readdirSync(folder, {withFileTypes: true})
    .filter(
      entry =>
        entry.isFile() &&
        /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(entry.name) &&
        !/\.(c?js|m?ts|json|rs)$/i.test(entry.name),
    )
    .map(({name}) => path.join(folder, name));
}

// What has no file with its license only says which one it is.
function standardText({name, license, authors}) {
  const ids = (license ?? '').split(/[^\w.-]+/);
  const id = STANDARD.find(id => ids.includes(id));
  if (!id) {
    return null;
  }
  const owners = authors.length > 0 ? authors.join(', ') : `the authors of ${name}`;
  return `Copyright (c) ${owners}\n\n${read(path.join(TEXTS, `standard/${id}.txt`))}`;
}

function fromPackage(details, folder) {
  const {name, version} = details;
  const texts = licenseFiles(folder).map(read);
  if (texts.length === 0) {
    texts.push(standardText(details));
  }
  return {name: `${name} ${version}`, texts: texts.filter(Boolean)};
}

// Of the npm packages that the files are in. The app's own code isn't in any.
function ofNpm(files) {
  const folders = new Set();
  for (const file of files) {
    const [inPackage] = file.match(/^.*[\\/]node_modules[\\/](@[^\\/]+[\\/])?[^\\/]+/) ?? [];
    if (inPackage) {
      folders.add(inPackage);
    }
  }
  return Array.from(folders, folder => {
    const {name, version, license, author} = JSON.parse(read(path.join(folder, 'package.json')));
    const owner = typeof author === 'string' ? author : author?.name;
    return fromPackage({name, version, license, authors: owner ? [owner] : []}, folder);
  });
}

// Repositories with several packages often have the license only once. Cargo marks the folder of
// each with a file.
function findInRepository(folder) {
  let current = folder;
  while (licenseFiles(current).length === 0) {
    if (fs.existsSync(path.join(current, '.cargo-ok'))) {
      return folder;
    }
    current = path.dirname(current);
  }
  return current;
}

// Each file has the license of something, and its name.
function ofFolder(folder) {
  return fs.readdirSync(folder).map(file => ({
    name: path.basename(file, '.txt'),
    texts: [read(path.join(folder, file))],
  }));
}

// Of the packages in a program, which `cargo metadata` lists.
function ofCargo({packages, resolve}, manifest) {
  const byId = new Map(packages.map(each => [each.id, each]));
  const nodes = new Map(resolve.nodes.map(node => [node.id, node]));
  const found = new Set();
  const add = id => {
    if (found.has(id)) {
      return;
    }
    found.add(id);
    for (const {pkg, dep_kinds: kinds} of nodes.get(id).deps) {
      // Others only build or test it.
      if (kinds.some(({kind}) => kind === null)) {
        add(pkg);
      }
    }
  };
  add(packages.find(each => each.manifest_path === manifest).id);
  return Array.from(found, id => byId.get(id)).flatMap(each => {
    const folder = path.dirname(each.manifest_path);
    // Those without a source are the app's own, or in npm packages. They can come with libraries.
    if (each.source === null) {
      const licenses = path.join(folder, 'licenses');
      return fs.existsSync(licenses) ? ofFolder(licenses) : [];
    }
    return fromPackage(each, each.source.startsWith('git+') ? findInRepository(folder) : folder);
  });
}

// Of what the packages in C++ were made of. `outputs` has where each package has put it.
function ofCpp(outputs) {
  const sources = path.join(outputs.get('thinpane-runtime'), 'build/_deps');
  const entries = fs
    .readdirSync(sources)
    .filter(name => name.endsWith('-src'))
    .map(name => ({
      name: name.slice(0, -'-src'.length),
      texts: licenseFiles(path.join(sources, name)).map(read),
    }));
  // What Hermes has of others.
  const external = path.join(sources, 'hermes-src/external');
  const [dtoa] = read(path.join(external, 'dtoa/dtoa.c')).match(/\/\*[^]*?\*\//);
  entries.push(
    {name: 'LLVM', texts: [read(path.join(external, 'llvh/LICENSE.txt'))]},
    {name: 'dtoa', texts: [dtoa]},
    {name: 'Skia', texts: [read(path.join(outputs.get('skia-bindings'), 'skia/LICENSE_SKIA'))]},
  );
  return entries.concat(ofFolder(path.join(TEXTS, 'skia')));
}

function ofRust() {
  const details = {name: 'Rust', license: 'MIT', authors: ['The Rust Project Developers']};
  return {name: "Rust's standard library", texts: [standardText(details)]};
}

// Of libraries that come from packages of Debian or Ubuntu.
function ofDebian(files) {
  const printed = execFileSync('dpkg', ['--search', ...files], {encoding: 'utf8'});
  const names = printed.split('\n').filter(Boolean).map(line => line.split(':')[0]);
  return Array.from(new Set(names), name => ({
    name,
    texts: [read(`/usr/share/doc/${name}/copyright`)],
  }));
}

// Each text is only once in the file, with all that it's for.
function writeLicenses(file, entries) {
  const byText = new Map();
  for (const {name, texts} of entries) {
    if (texts.length === 0) {
      console.warn(`warning: nothing says what the license of ${name} is`);
    }
    for (const text of texts) {
      const key = text.replace(/\s+/g, ' ').trim();
      const group = byText.get(key) ?? {names: new Set(), text: text.trim()};
      group.names.add(name);
      byText.set(key, group);
    }
  }
  const order = (a, b) => a.localeCompare(b, 'en');
  const sections = Array.from(byText.values(), ({names, text}) => ({
    names: Array.from(names).sort(order).join(', '),
    text,
  })).sort((a, b) => order(a.names, b.names));
  const line = '-'.repeat(80);
  fs.writeFileSync(
    file,
    ['This app has software of others in it, under these licenses.']
      .concat(sections.map(({names, text}) => `${line}\n${names}\n${line}\n\n${text}`))
      .join('\n\n') + '\n',
  );
}

module.exports = {ofCargo, ofCpp, ofDebian, ofNpm, ofRust, writeLicenses};
