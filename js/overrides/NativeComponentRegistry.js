// Has components for libraries whose native code would do nothing on a desktop.

import * as Registry from '#react-native/Libraries/NativeComponent/NativeComponentRegistry';

// By the name of the native one. React Native isn't loaded yet when this is.
const components = new Map([
  // Of react-native-safe-area-context.
  ['RNCSafeAreaProvider', () => require('./SafeAreaProvider').default],
  ['RNCSafeAreaView', () => require('react-native').View],
]);

export * from '#react-native/Libraries/NativeComponent/NativeComponentRegistry';

export function get(name, viewConfigProvider) {
  const component = components.get(name);
  return component ? component() : Registry.get(name, viewConfigProvider);
}
