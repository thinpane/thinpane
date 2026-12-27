import {useEffect, useRef} from 'react';
import {AccessibilityInfo, Animated, I18nManager, Pressable, StyleSheet, useAnimatedValue} from 'react-native';

import {ACCENT} from './Button';

const DURATION = 150;

export default function Switch({
  ref,
  accessibilityState,
  disabled,
  onChange,
  onValueChange,
  role,
  accessibilityRole = role ? undefined : 'switch',
  style,
  thumbColor,
  trackColor,
  value,
  ...props
}) {
  const isOn = value === true;
  const isDisabled = disabled ?? accessibilityState?.disabled;
  const position = useSlide(isOn);

  const change = event => {
    const nativeEvent = {target: event.nativeEvent.target, value: !isOn};
    onChange?.(Object.create(event, {nativeEvent: {value: nativeEvent}}));
    onValueChange?.(!isOn);
  };

  const track = (color, opacity) => (
    <Animated.View style={[styles.track, {backgroundColor: color, opacity}]} />
  );
  return (
    <Pressable
      {...props}
      ref={ref}
      role={role}
      accessibilityRole={accessibilityRole}
      accessibilityState={{...accessibilityState, checked: isOn}}
      cancelable={false}
      disabled={isDisabled}
      onPress={change}
      style={[styles.switch, isDisabled && styles.disabled, style]}>
      {/* Not one that changes its color: not all colors can be mixed. */}
      {track(trackColor?.false ?? '#8a8a8a', Animated.subtract(1, position))}
      {track(trackColor?.true ?? ACCENT, position)}
      <Animated.View
        style={[
          styles.thumb,
          {
            backgroundColor: thumbColor ?? '#ffffff',
            transform: [{translateX: Animated.multiply(position, DISTANCE)}],
          },
        ]}
      />
    </Pressable>
  );
}

/** From 0 for off to 1 for on. It moves, if that's fine with the user. */
function useSlide(isOn) {
  const position = useAnimatedValue(isOn ? 1 : 0);
  const shown = useRef(isOn);
  useEffect(() => {
    if (shown.current === isOn) {
      return;
    }
    shown.current = isOn;
    AccessibilityInfo.isReduceMotionEnabled().then(isReduced =>
      Animated.timing(position, {
        toValue: isOn ? 1 : 0,
        duration: isReduced ? 0 : DURATION,
        useNativeDriver: true,
      }).start(),
    );
  }, [isOn, position]);
  return position;
}

const WIDTH = 44;
const HEIGHT = 24;
const SPACE = 2;
// From off to on.
const DISTANCE = I18nManager.isRTL ? HEIGHT - WIDTH : WIDTH - HEIGHT;

const styles = StyleSheet.create({
  switch: {width: WIDTH, height: HEIGHT, borderRadius: HEIGHT / 2, alignSelf: 'flex-start'},
  disabled: {opacity: 0.5},
  track: {
    position: 'absolute',
    width: WIDTH,
    height: HEIGHT,
    borderRadius: HEIGHT / 2,
    pointerEvents: 'none',
  },
  thumb: {
    position: 'absolute',
    top: SPACE,
    start: SPACE,
    width: HEIGHT - 2 * SPACE,
    height: HEIGHT - 2 * SPACE,
    borderRadius: HEIGHT / 2 - SPACE,
    boxShadow: '0 1px 2px #00000040',
    pointerEvents: 'none',
  },
});
