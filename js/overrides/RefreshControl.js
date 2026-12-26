import {useLayoutEffect, useRef, useState} from 'react';
import {ActivityIndicator, Animated, StyleSheet, useAnimatedValue, View} from 'react-native';
import * as NativeComponentRegistry from '#react-native/Libraries/NativeComponent/NativeComponentRegistry';

import {ACCENT} from './Button';

// The one that React Native has for Android, which also says how far a touchpad pulls it.
const NativeRefreshControl = NativeComponentRegistry.get('AndroidSwipeRefreshLayout', () => ({
  uiViewClassName: 'AndroidSwipeRefreshLayout',
  directEventTypes: {topPull: {registrationName: 'onPull'}},
  validAttributes: {enabled: true, refreshing: true},
}));

/**
 * Around a `ScrollView`, as on Android. Only fingers can pull to refresh, on a touchscreen or
 * a touchpad.
 */
export default function RefreshControl({
  children,
  colors,
  enabled = true,
  onRefresh,
  progressBackgroundColor,
  progressViewOffset = 0,
  ref,
  refreshing,
  size,
  style,
  testID,
  tintColor,
  title,
}) {
  // An app that only has iOS's color picked it for its own background.
  const isPlain = tintColor != null && !colors?.length && progressBackgroundColor == null;
  const {handlers, isPulled, isFarEnough, progress} = usePull(
    enabled ? onRefresh : null,
    refreshing,
  );
  const translateY = progress.interpolate({inputRange: [0, 1], outputRange: [-40, 0]});
  const pulled = {opacity: progress, transform: [{translateY}]};
  return (
    <NativeRefreshControl
      ref={ref}
      testID={testID}
      style={style}
      enabled={enabled && onRefresh != null}
      refreshing={refreshing}
      {...handlers}>
      {children}
      {(refreshing || isPulled) && (
        <Animated.View
          style={[styles.place, {top: progressViewOffset + SPACE}, pulled]}>
          <View
            style={[
              styles.circle,
              !isPlain && styles.raised,
              !isPlain && {backgroundColor: progressBackgroundColor ?? '#ffffff'},
            ]}>
            <ActivityIndicator
              animating={refreshing || isFarEnough}
              hidesWhenStopped={false}
              aria-label={title}
              color={colors?.[0] ?? tintColor ?? ACCENT}
              size={size === 'large' ? 'large' : 'small'}
            />
          </View>
        </Animated.View>
      )}
    </NativeRefreshControl>
  );
}

/**
 * Follows fingers that pull down where nothing scrolls. Where something does, one on a
 * touchscreen is taken from the app after 8 pixels, so this waits for a little more. For a
 * touchpad, the window finds that out.
 */
function usePull(onRefresh, refreshing) {
  const start = useRef(null);
  // From 0 to 1, which is far enough.
  const pull = useRef(0);
  const [isPulled, setPulled] = useState(false);
  const [isFarEnough, setFarEnough] = useState(false);
  const progress = useAnimatedValue(refreshing ? 1 : 0);

  // From here on it's the app that shows it.
  if (refreshing && isPulled) {
    setPulled(false);
    setFarEnough(false);
  }
  useLayoutEffect(() => {
    if (refreshing) {
      pull.current = 0;
      progress.setValue(1);
    }
  }, [refreshing, progress]);

  const pullTo = distance => {
    if (refreshing) {
      return;
    }
    pull.current = Math.min(Math.max(distance / DISTANCE, 0), 1);
    progress.setValue(pull.current);
    setPulled(true);
    setFarEnough(pull.current === 1);
  };
  const goBack = () => {
    if (refreshing) {
      return;
    }
    pull.current = 0;
    setFarEnough(false);
    Animated.timing(progress, {toValue: 0, duration: 150, useNativeDriver: true}).start(
      ({finished}) => finished && setPulled(false),
    );
  };
  const letGo = () => {
    const wasFarEnough = pull.current === 1;
    goBack();
    if (wasFarEnough) {
      onRefresh?.();
    }
  };
  const handlers = {
    onPull({nativeEvent: {distance, isOver}}) {
      pullTo(distance);
      if (isOver) {
        letGo();
      }
    },
    onStartShouldSetResponderCapture({nativeEvent: {pageX, pageY, touches}}) {
      if (touches.length === 1) {
        start.current = {x: pageX, y: pageY};
      }
      return false;
    },
    onMoveShouldSetResponderCapture({nativeEvent: {identifier, pageX, pageY, touches}}) {
      const down = pageY - start.current?.y;
      const isDown = down >= START && down > Math.abs(pageX - start.current?.x);
      // The mouse is always number 0.
      const isFinger = identifier !== 0 && touches.length === 1;
      return onRefresh != null && !refreshing && isFinger && isDown;
    },
    onResponderGrant() {
      pullTo(0);
      // Nothing scrolls until the finger is lifted.
      return true;
    },
    onResponderMove({nativeEvent: {pageY}}) {
      pullTo(pageY - start.current.y - START);
    },
    onResponderRelease: letGo,
    onResponderTerminate: goBack,
    onResponderTerminationRequest: () => false,
  };
  return {handlers, isPulled, isFarEnough, progress};
}

/** How far a finger has to move until it pulls, and from there until it's enough. */
const START = 10;
const DISTANCE = 110;

const SPACE = 10;

const styles = StyleSheet.create({
  place: {position: 'absolute', left: 0, right: 0, alignItems: 'center', pointerEvents: 'none'},
  circle: {padding: 8, borderRadius: 100},
  raised: {boxShadow: '0 1px 4px #00000060'},
});
