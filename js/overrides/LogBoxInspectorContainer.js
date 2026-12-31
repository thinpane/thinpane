// Shows errors in front of everything else in the window. Phones put React Native's own in
// a window for it.

import {StyleSheet} from 'react-native';

import * as LogBoxData from '#react-native/Libraries/LogBox/Data/LogBoxData';
import LogBoxInspectorContainer from '#react-native/Libraries/LogBox/LogBoxInspectorContainer';
import ModalHostView from '#react-native/Libraries/Modal/RCTModalHostViewNativeComponent';

const minimize = () => LogBoxData.setSelectedLog(-1);

// Not a `Modal`, which would have the bars for errors in it too.
const ErrorScreen = ({selectedLogIndex}) =>
  selectedLogIndex >= 0 && (
    <ModalHostView
      accessibilityLabel="Error screen"
      accessibilityHint="Dismiss closes it"
      animationType="none"
      onRequestClose={minimize}
      style={styles.modal}>
      <LogBoxInspectorContainer />
    </ModalHostView>
  );

const styles = StyleSheet.create({
  modal: {position: 'absolute'},
});

export default LogBoxData.withSubscription(ErrorScreen);
