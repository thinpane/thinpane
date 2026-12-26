import {useLayoutEffect, useRef, useState} from 'react';
import {ActivityIndicator, Animated, StyleSheet, useAnimatedValue, View} from 'react-native';

import {ACCENT} from './Button';

/**
 * Around a `ScrollView`, as on Android. Only fingers can pull to refresh.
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
    <View ref={ref} testID={testID} style={style} {...handlers}>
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
    </View>
  );
}

/**
 * Follows a finger that pulls down where nothing scrolls. Where something does, the finger
 * is taken from the app after 8 pixels, so this waits for a little more.
 */
function usePull(onRefresh, refreshing) {
  const start = useRef(null);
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
      progress.setValue(1);
    }
  }, [refreshing, progress]);

  const goBack = () => {
    if (refreshing) {
      return;
    }
    setFarEnough(false);
    Animated.timing(progress, {toValue: 0, duration: 150, useNativeDriver: true}).start(
      ({finished}) => finished && setPulled(false),
    );
  };
  const handlers = {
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
      progress.setValue(0);
      setPulled(true);
      // Nothing scrolls until the finger is lifted.
      return true;
    },
    onResponderMove({nativeEvent: {pageY}}) {
      const pull = Math.min(Math.max((pageY - start.current.y - START) / DISTANCE, 0), 1);
      if (!refreshing) {
        progress.setValue(pull);
        setFarEnough(pull === 1);
      }
    },
    onResponderRelease() {
      goBack();
      if (isFarEnough) {
        onRefresh?.();
      }
    },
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
