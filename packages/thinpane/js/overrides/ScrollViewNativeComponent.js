// React Native's own, with a property that otherwise only Android has.

import ScrollViewNativeComponent, {
  __INTERNAL_VIEW_CONFIG,
} from '#react-native/Libraries/Components/ScrollView/ScrollViewNativeComponent';

// It's only read when the first one shows.
__INTERNAL_VIEW_CONFIG.validAttributes.persistentScrollbar = true;

export {__INTERNAL_VIEW_CONFIG};
export default ScrollViewNativeComponent;
