import {useEffect} from 'react';
import {Animated, Easing, StyleSheet, useAnimatedValue, View} from 'react-native';

const SIZES = {small: 20, large: 36};

export default function ActivityIndicator({
  ref,
  animating = true,
  color,
  hidesWhenStopped = true,
  onLayout,
  size = 'small',
  style,
  ...props
}) {
  const length = SIZES[size] ?? size;
  const isShown = animating || !hidesWhenStopped;
  return (
    <View onLayout={onLayout} style={[styles.container, style]}>
      <View
        accessible
        accessibilityRole={props.role ? undefined : 'progressbar'}
        aria-busy={animating}
        {...props}
        aria-hidden={!isShown || props['aria-hidden']}
        ref={ref}
        style={{width: length, height: length}}>
        {isShown && <Ring color={color ?? '#999999'} size={length} isTurning={animating} />}
      </View>
    </View>
  );
}

/** Turns even if the user wants less motion, because it would look stuck otherwise. */
function Ring({color, size, isTurning}) {
  const turn = useAnimatedValue(0);
  useEffect(() => {
    if (isTurning) {
      const config = {toValue: 1, duration: 1000, easing: Easing.linear, useNativeDriver: true};
      const animation = Animated.loop(Animated.timing(turn, config));
      animation.start();
      return () => animation.stop();
    }
  }, [isTurning, turn]);
  const rotate = turn.interpolate({inputRange: [0, 1], outputRange: ['0deg', '360deg']});

  const width = Math.max(1, Math.round(size / 9));
  // Makes an end round. They're where the borders of two sides meet, which is
  // between pixels, where only transforms can move something.
  const center = size / 2 - width * 1.5;
  const distance = ((size - width) / 2) * Math.SQRT1_2;
  const end = direction => (
    <View
      style={{
        position: 'absolute',
        top: 0,
        left: 0,
        width,
        height: width,
        borderRadius: width / 2,
        backgroundColor: color,
        transform: [
          {translateX: center + direction * distance},
          {translateY: center - distance},
        ],
      }}
    />
  );
  return (
    <Animated.View
      style={[
        StyleSheet.absoluteFill,
        {
          borderRadius: size / 2,
          borderWidth: width,
          borderColor: color,
          borderTopColor: 'transparent',
          transform: [{rotate}],
        },
      ]}>
      {end(-1)}
      {end(1)}
    </Animated.View>
  );
}

const styles = StyleSheet.create({
  container: {alignItems: 'center', justifyContent: 'center'},
});
