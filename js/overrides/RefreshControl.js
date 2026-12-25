import {ActivityIndicator, StyleSheet, View} from 'react-native';

import {ACCENT} from './Button';

/**
 * Around a `ScrollView`, as on Android. A mouse can't pull to refresh, so this only shows
 * when the app does.
 */
export default function RefreshControl({
  children,
  colors,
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
  return (
    <View ref={ref} testID={testID} style={style}>
      {children}
      {refreshing && (
        <View style={[styles.place, {top: progressViewOffset + SPACE}]}>
          <View
            style={[
              styles.circle,
              !isPlain && styles.raised,
              !isPlain && {backgroundColor: progressBackgroundColor ?? '#ffffff'},
            ]}>
            <ActivityIndicator
              aria-label={title}
              color={colors?.[0] ?? tintColor ?? ACCENT}
              size={size === 'large' ? 'large' : 'small'}
            />
          </View>
        </View>
      )}
    </View>
  );
}

const SPACE = 10;

const styles = StyleSheet.create({
  place: {position: 'absolute', left: 0, right: 0, alignItems: 'center', pointerEvents: 'none'},
  circle: {padding: 8, borderRadius: 100},
  raised: {boxShadow: '0 1px 4px #00000060'},
});
