import {useLayoutEffect, useRef} from 'react';
import {View} from 'react-native';
import useMergeRefs from '#react-native/Libraries/Utilities/useMergeRefs';

const NO_INSETS = {top: 0, right: 0, bottom: 0, left: 0};

/** Says where it is in the window, and that nothing covers its edges. */
export default function SafeAreaProvider({onInsetsChange, onLayout, ref, ...props}) {
  const view = useRef(null);
  const report = () => {
    const {x, y, width, height} = view.current.getBoundingClientRect();
    onInsetsChange?.({nativeEvent: {insets: NO_INSETS, frame: {x, y, width, height}}});
  };
  // The library shows nothing until it knows, so this is before the first frame.
  useLayoutEffect(report, []);
  return (
    <View
      {...props}
      ref={useMergeRefs(view, ref)}
      onLayout={event => {
        report();
        onLayout?.(event);
      }}
    />
  );
}
