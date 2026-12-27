// The Metro config for apps. One bundle runs on Linux, macOS and Windows.

const path = require('node:path');
const {getDefaultConfig, mergeConfig} = require('@react-native/metro-config');

// Not `macos` or `windows`: libraries' files for those are written for
// react-native-macos and react-native-windows, and need their native code.
const PLATFORM = 'thinpane';
const OVERRIDES = path.join(__dirname, 'overrides');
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
  'Libraries/Vibration/Vibration.js': path.join(OVERRIDES, 'Vibration.js'),
  [`${SPECS}/NativeExceptionsManager.js`]: path.join(OVERRIDES, 'Unused.js'),
  [`${SPECS}/NativeStatusBarManagerAndroid.js`]: path.join(OVERRIDES, 'Unused.js'),
  [`${SPECS}/NativeStatusBarManagerIOS.js`]: path.join(OVERRIDES, 'Unused.js'),
  'src/private/devsupport/devmenu/specs/NativeDevMenu.js': path.join(OVERRIDES, 'Unused.js'),
};

function getThinpaneConfig(projectRoot) {
  const reactNative = path.dirname(
    require.resolve('react-native/package.json', {paths: [projectRoot]}),
  );
  const replacements = new Map(
    Object.entries(overrides).map(([original, replacement]) => [
      path.join(reactNative, original),
      path.resolve(reactNative, replacement),
    ]),
  );

  const defaults = getDefaultConfig(projectRoot);
  // Cargo's folder has none of the app's files, and too many for Metro to watch.
  const cargoFolder = path.join(projectRoot, 'target').replace(/[\\^$.*+?()[\]{}|]/g, '\\$&');

  return mergeConfig(defaults, {
    resolver: {
      blockList: [defaults.resolver.blockList, new RegExp(`^${cargoFolder}(?:$|[\\\\/])`)].flat(),
      platforms: [PLATFORM],
      resolveRequest(context, moduleName, platform) {
        if (platform !== PLATFORM) {
          return context.resolveRequest(context, moduleName, platform);
        }
        // React Native has no desktop version of its platform-specific modules.
        // Android's are what its own desktop test host runs.
        const name = moduleName.replace(INTERNALS, 'react-native/');
        const inReactNative =
          context.originModulePath.startsWith(reactNative + path.sep) ||
          name.startsWith('react-native/');
        const resolved = context.resolveRequest(
          context,
          name,
          inReactNative ? 'android' : platform,
        );
        const replacement = replacements.get(resolved.filePath);
        // Ours may use the ones they replace. It can't depend on which module asks, as Metro
        // remembers the answer for its whole folder.
        const isNeeded = replacement && !INTERNALS.test(moduleName);
        return isNeeded ? {type: 'sourceFile', filePath: replacement} : resolved;
      },
    },
  });
}

module.exports = {getDefaultConfig: getThinpaneConfig};
