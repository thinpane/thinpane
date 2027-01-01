// How Metro bundles apps. One bundle runs on Linux, macOS and Windows.

const fs = require('node:fs');
const path = require('node:path');
const {getDefaultConfig, mergeConfig} = require('@react-native/metro-config');
const metro = require('metro');
const {resolveWorkspaceRoot} = require('resolve-workspace-root');

// Not `macos` or `windows`: libraries' files for those are written for
// react-native-macos and react-native-windows, and need their native code.
const PLATFORM = 'thinpane';
const OVERRIDES = path.join(__dirname, 'overrides');
// Made by `patch.js`.
const PATCHED = path.join(__dirname, 'patched');
// Our modules import React Native's own files with this instead of its name, which
// Babel adds warnings for that are meant for apps.
const INTERNALS = /^#react-native\//;

// React Native's modules we replace, by their path in the package.
const SPECS = 'src/private/specs_DEPRECATED/modules';
const overrides = {
  'Libraries/Alert/Alert.js': path.join(OVERRIDES, 'Alert.js'),
  // Android's asks its view managers for the numbers of events.
  'Libraries/Components/AccessibilityInfo/legacySendAccessibilityEvent.android.js': path.join(
    OVERRIDES,
    'legacySendAccessibilityEvent.js',
  ),
  'Libraries/Components/ActivityIndicator/ActivityIndicator.js': path.join(
    OVERRIDES,
    'ActivityIndicator.js',
  ),
  'Libraries/Components/Button.js': path.join(OVERRIDES, 'Button.js'),
  'Libraries/Components/RefreshControl/RefreshControl.js': path.join(
    OVERRIDES,
    'RefreshControl.js',
  ),
  'Libraries/Components/ScrollView/ScrollViewNativeComponent.js': path.join(
    OVERRIDES,
    'ScrollViewNativeComponent.js',
  ),
  'Libraries/Components/ScrollView/processDecelerationRate.js': path.join(
    OVERRIDES,
    'processDecelerationRate.js',
  ),
  'Libraries/Components/Switch/Switch.js': path.join(OVERRIDES, 'Switch.js'),
  // The one that says it only works on Android.
  'Libraries/Components/ToastAndroid/ToastAndroid.android.js':
    'Libraries/Components/ToastAndroid/ToastAndroidFallback.js',
  // Android's sets properties that native images only have on Android.
  'Libraries/Image/Image.android.js': 'Libraries/Image/Image.ios.js',
  'Libraries/LogBox/LogBoxInspectorContainer.js': path.join(
    OVERRIDES,
    'LogBoxInspectorContainer.js',
  ),
  'Libraries/NativeComponent/NativeComponentRegistry.js': path.join(
    OVERRIDES,
    'NativeComponentRegistry.js',
  ),
  'Libraries/NativeComponent/PlatformBaseViewConfig.js': path.join(
    OVERRIDES,
    'PlatformBaseViewConfig.js',
  ),
  'Libraries/ReactNative/renderApplication.js': path.join(OVERRIDES, 'renderApplication.js'),
  'Libraries/StyleSheet/PlatformColorValueTypes.android.js': path.join(
    OVERRIDES,
    'PlatformColorValueTypes.js',
  ),
  'Libraries/Utilities/Platform.android.js': path.join(OVERRIDES, 'Platform.js'),
  'Libraries/Utilities/useWindowDimensions.js': path.join(
    OVERRIDES,
    'useWindowDimensions.js',
  ),
  'Libraries/Vibration/Vibration.js': path.join(OVERRIDES, 'Vibration.js'),
  [`${SPECS}/NativeExceptionsManager.js`]: path.join(OVERRIDES, 'Unused.js'),
  [`${SPECS}/NativeStatusBarManagerAndroid.js`]: path.join(OVERRIDES, 'Unused.js'),
  [`${SPECS}/NativeStatusBarManagerIOS.js`]: path.join(OVERRIDES, 'Unused.js'),
  'src/private/devsupport/devmenu/specs/NativeDevMenu.js': path.join(OVERRIDES, 'Unused.js'),
};

// Our patched versions of a package's modules, by the paths of the originals.
function findPatched(name, directory) {
  const patched = path.join(PATCHED, name);
  return fs
    .readdirSync(patched, {recursive: true, withFileTypes: true})
    .filter(entry => entry.isFile())
    .map(entry => path.join(entry.parentPath, entry.name))
    .map(file => [path.join(directory, path.relative(patched, file)), file]);
}

// The folder that all of the app's own code is in, which may be in other packages too.
function findCodeRoot(projectRoot) {
  return resolveWorkspaceRoot(projectRoot) ?? projectRoot;
}

// Adds what we need to a project's own config, which may be the one of its mobile app.
async function loadConfig(projectRoot) {
  const config = await metro.loadConfig({cwd: projectRoot}, getDefaultConfig(projectRoot));
  const {blockList, resolveRequest} = config.resolver;
  const {customizeFrame} = config.symbolicator;

  const reactNative = path.dirname(
    require.resolve('react-native/package.json', {paths: [projectRoot]}),
  );
  const replacements = new Map(
    Object.entries(overrides).map(([original, replacement]) => [
      path.join(reactNative, original),
      path.resolve(reactNative, replacement),
    ]),
  );

  const virtualizedLists = path.dirname(
    require.resolve('@react-native/virtualized-lists/package.json', {paths: [reactNative]}),
  );
  const patched = new Map([
    ...findPatched('react-native', reactNative),
    ...findPatched('virtualized-lists', virtualizedLists),
  ]);
  // Errors are shown without what's in there. React Native only knows some of its folders.
  const frameworks = [reactNative, virtualizedLists, __dirname].map(folder => folder + path.sep);
  const originals = new Map([...patched].map(([original, file]) => [file, original]));

  // Metro only finds what's in these. In a workspace, the app's packages are outside of its folder.
  const folders = [...new Set([projectRoot, findCodeRoot(projectRoot)])];

  // Cargo's folders have none of the app's files, and too many for Metro to watch.
  // On Windows, Metro looks for them with either kind of slash.
  const cargoFolders = folders.map(folder => {
    const names = path.join(folder, 'target').split(path.sep);
    const escaped = names.map(name => name.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&'));
    return new RegExp(`^${escaped.join('[\\\\/]')}(?:$|[\\\\/])`);
  });

  return mergeConfig(config, {
    watchFolders: [...config.watchFolders, ...folders.slice(1)],
    symbolicator: {
      async customizeFrame(frame) {
        const customized = await customizeFrame(frame);
        const isOurs = frameworks.some(folder => frame.file?.startsWith(folder));
        return isOurs ? {...customized, collapse: true} : customized;
      },
    },
    resolver: {
      blockList: [blockList ?? [], cargoFolders].flat(),
      platforms: [PLATFORM],
      resolveRequest(metroContext, moduleName, platform) {
        // What patched modules import is next to the originals.
        const origin = metroContext.originModulePath;
        const context = {...metroContext, originModulePath: originals.get(origin) ?? origin};
        // React Native has no desktop version of its platform-specific modules.
        // Android's are what its own desktop test host runs.
        const name = moduleName.replace(INTERNALS, 'react-native/');
        const inReactNative =
          context.originModulePath.startsWith(reactNative + path.sep) ||
          name.startsWith('react-native/');
        const resolved = (resolveRequest ?? context.resolveRequest)(
          context,
          name,
          inReactNative ? 'android' : platform,
        );
        if (patched.has(resolved.filePath)) {
          return {type: 'sourceFile', filePath: patched.get(resolved.filePath)};
        }
        const replacement = replacements.get(resolved.filePath);
        // Ours may use the ones they replace. It can't depend on which module asks, as Metro
        // remembers the answer for its whole folder.
        const isNeeded = replacement && !INTERNALS.test(moduleName);
        return isNeeded ? {type: 'sourceFile', filePath: replacement} : resolved;
      },
    },
  });
}

module.exports = {findCodeRoot, loadConfig};
