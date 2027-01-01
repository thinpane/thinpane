// Makes one file of an app that people can download and open: an AppImage, which runs on most
// systems with Linux. It's built in a container with an older one, as it wouldn't run on systems
// that are older than where it was built.

const {spawnSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const {bundle} = require('./bundle');
const {findCodeRoot} = require('./metro-config');
const {UserError} = require('./user-error');

const CONTAINER = path.join(__dirname, 'appimage');

function run(command, args) {
  const {status, error} = spawnSync(command, args, {stdio: ['ignore', 'inherit', 'inherit']});
  if (status !== 0) {
    throw error ?? new Error(`\`${command} ${args[0]}\` failed`);
  }
}

function succeeds(command, args) {
  return spawnSync(command, args, {stdio: 'ignore'}).status === 0;
}

function readDetails(root) {
  const read = name => JSON.parse(fs.readFileSync(path.join(root, name), 'utf8'));
  const {id, name, icon, files = [], linux = {}} = read('app.json');
  const {version, description} = read('package.json');
  for (const [file, field, value] of [
    ['app.json', 'id', id],
    ['app.json', 'name', name],
    ['package.json', 'version', version],
  ]) {
    if (typeof value !== 'string' || value === '') {
      throw new UserError(`${file} needs a \`${field}\``);
    }
  }
  if (icon && !['.png', '.svg'].includes(path.extname(icon))) {
    throw new UserError(`The icon has to be a PNG or an SVG, and \`${icon}\` isn't`);
  }
  for (const file of files) {
    const [first] = path.normalize(file).split(path.sep);
    if (path.isAbsolute(file) || first === '..' || first === '.') {
      throw new UserError(
        `\`files\` can only have what's in the app's folder, and \`${file}\` isn't`,
      );
    }
  }
  return {id, name, version, description, icon, files, categories: linux.categories ?? []};
}

// What desktops and tools for AppImages show of the app. `build.js` adds the program's name.
function desktopEntry({id, name, description, icon, categories}) {
  const escape = text => text.replaceAll('\\', '\\\\').replace(/\s+/g, ' ');
  const lines = [
    '[Desktop Entry]',
    'Type=Application',
    `Name=${escape(name)}`,
    description && `Comment=${escape(description)}`,
    icon && `Icon=${id}`,
    categories.length > 0 && `Categories=${categories.join(';')};`,
  ];
  return `${lines.filter(Boolean).join('\n')}\n`;
}

// Returns the files that are in the bundle.
async function layOut(root, entry, details, folder) {
  const {id, icon, files} = details;
  // It's where the program goes, which looks for them next to it.
  const programs = path.join(folder, 'usr/bin');
  const bundled = await bundle(root, entry, path.join(programs, 'index.bundle'));
  for (const file of files) {
    fs.cpSync(path.join(root, file), path.join(programs, file), {recursive: true});
  }
  if (icon) {
    const name = `${id}${path.extname(icon)}`;
    fs.copyFileSync(path.join(root, icon), path.join(folder, name));
    fs.symlinkSync(name, path.join(folder, '.DirIcon'));
  }
  return bundled;
}

function findContainers() {
  const command = ['podman', 'docker'].find(name => succeeds(name, ['--version']));
  if (!command) {
    throw new UserError('Packaging needs Podman or Docker, as it builds the app in a container');
  }
  return command;
}

// Makes the image only once, until what's in it changes.
function prepareImage(containers) {
  const recipe = path.join(CONTAINER, 'Containerfile');
  const hash = createHash('sha256').update(fs.readFileSync(recipe)).digest('hex');
  const image = `thinpane-appimage:${hash.slice(0, 12)}`;
  if (!succeeds(containers, ['image', 'inspect', image])) {
    run(containers, ['build', '--tag', image, '--file', recipe, CONTAINER]);
  }
  return image;
}

async function makePackage(root, entry) {
  if (process.platform !== 'linux' || process.arch !== 'x64') {
    throw new UserError('Apps can only be packaged on Linux with an x86-64 processor.');
  }
  const details = readDetails(root);
  const containers = findContainers();
  const image = prepareImage(containers);

  const target = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');
  const work = path.join(target, 'package');
  const folder = path.join(work, 'AppDir');
  fs.rmSync(folder, {recursive: true, force: true});
  const bundled = await layOut(root, entry, details, folder);
  const bundledList = path.join(work, 'bundled.json');
  fs.writeFileSync(bundledList, JSON.stringify(bundled));

  const desktop = path.join(folder, `${details.id}.desktop`);
  fs.writeFileSync(desktop, desktopEntry(details));
  const fileName = details.name.replace(/[\s/]+/g, '-');
  const output = path.join(work, `${fileName}-${details.version}-x86_64.AppImage`);
  // Everything has the same path in it, so that links between packages work.
  const shared = new Set([findCodeRoot(root), target]);
  run(containers, [
    'run',
    '--rm',
    '--init',
    // Otherwise systems with SELinux don't let it read them.
    '--security-opt=label=disable',
    // What it makes belongs to the user. In Podman, `root` is already that.
    ...(containers === 'docker' ? [`--user=${process.getuid()}:${process.getgid()}`] : []),
    ...Array.from(shared, shared => `--volume=${shared}:${shared}`),
    `--workdir=${root}`,
    '--env=HOME=/tmp',
    // Apart from those of other builds, as programs made on newer systems don't run in it.
    `--env=CARGO_HOME=${path.join(work, 'cargo')}`,
    `--env=CARGO_TARGET_DIR=${path.join(work, 'build')}`,
    image,
    'node',
    path.join(fs.realpathSync(CONTAINER), 'build.js'),
    root,
    folder,
    desktop,
    bundledList,
    output,
  ]);
  console.log(`\nMade ${path.relative(process.cwd(), output)}`);
}

module.exports = {makePackage};
