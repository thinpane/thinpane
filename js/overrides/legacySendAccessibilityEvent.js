// For `AccessibilityInfo.setAccessibilityFocus`, which takes a view's tag.

import {getFabricUIManager} from '#react-native/Libraries/ReactNative/FabricUIManager';

export default function legacySendAccessibilityEvent(reactTag, eventType) {
  const manager = getFabricUIManager();
  const node = manager.findShadowNodeByTag_DEPRECATED(reactTag);
  if (node != null) {
    manager.sendAccessibilityEvent(node, eventType);
  }
}
