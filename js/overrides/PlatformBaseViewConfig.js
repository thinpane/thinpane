// The properties every native view has. Others don't reach native code.

import AndroidViewConfig from '#react-native/Libraries/NativeComponent/BaseViewConfig';

export default {
  ...AndroidViewConfig,
  validAttributes: {
    ...AndroidViewConfig.validAttributes,
    // Only iOS has these.
    accessibilityElementsHidden: true,
    accessibilityViewIsModal: true,
    cursor: true,
    // Android sends these events to all views, but React Native's C++ only to those
    // that have a listener.
    onPointerDown: true,
    onPointerDownCapture: true,
    onPointerUp: true,
    onPointerUpCapture: true,
  },
};
