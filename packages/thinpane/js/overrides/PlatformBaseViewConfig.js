// The properties every native view has. Others don't reach native code.

import {filterAttribute} from '#react-native/Libraries/Components/View/ReactNativeStyleAttributes';
import AndroidViewConfig from '#react-native/Libraries/NativeComponent/BaseViewConfig';

export default {
  ...AndroidViewConfig,
  directEventTypes: {
    ...AndroidViewConfig.directEventTypes,
    // Only iOS has this, and the first ones below.
    topAccessibilityTap: {registrationName: 'onAccessibilityTap'},
    topDragEnter: {registrationName: 'onDragEnter'},
    topDragLeave: {registrationName: 'onDragLeave'},
    topDrop: {registrationName: 'onDrop'},
    // Of our `SelectionArea`.
    topCopyRows: {registrationName: 'onCopyRows'},
    topRowsUnmounted: {registrationName: 'onRowsUnmounted'},
  },
  validAttributes: {
    ...AndroidViewConfig.validAttributes,
    accessibilityElementsHidden: true,
    accessibilityViewIsModal: true,
    onAccessibilityTap: true,
    backdropFilter: filterAttribute,
    cursor: true,
    onDragEnter: true,
    onDragLeave: true,
    onDrop: true,
    // Of our `SelectionArea` and `SelectionItem`.
    selectionRole: true,
    selectionRows: true,
    shadowOffset: true,
    shadowOpacity: true,
    shadowRadius: true,
    // Android sends these events to all views, but React Native's C++ only to those
    // that have a listener.
    onPointerDown: true,
    onPointerDownCapture: true,
    onPointerUp: true,
    onPointerUpCapture: true,
    style: {
      ...AndroidViewConfig.validAttributes.style,
      // Not in React Native yet.
      backdropFilter: filterAttribute,
    },
  },
};
