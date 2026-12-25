// The properties every native view has. Others don't reach native code.

import AndroidViewConfig from '#react-native/Libraries/NativeComponent/BaseViewConfig';

export default {
  ...AndroidViewConfig,
  directEventTypes: {
    ...AndroidViewConfig.directEventTypes,
    // Only iOS has this, and the first ones below.
    topAccessibilityTap: {registrationName: 'onAccessibilityTap'},
  },
  validAttributes: {
    ...AndroidViewConfig.validAttributes,
    accessibilityElementsHidden: true,
    accessibilityViewIsModal: true,
    onAccessibilityTap: true,
    cursor: true,
    shadowOffset: true,
    shadowOpacity: true,
    shadowRadius: true,
    // Android sends these events to all views, but React Native's C++ only to those
    // that have a listener.
    onPointerDown: true,
    onPointerDownCapture: true,
    onPointerUp: true,
    onPointerUpCapture: true,
  },
};
