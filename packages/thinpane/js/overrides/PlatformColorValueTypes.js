// The colors that all desktops have, by their names in CSS. React Native's is for the
// names that Android has.

import parsePlatformColorArgs from '#react-native/Libraries/StyleSheet/parsePlatformColorArgs';

const NAMES = ['AccentColor', 'AccentColorText'];

/** The first of the colors that there is, or else the fallback. */
export function PlatformColor(...args) {
  const {names, fallback} = parsePlatformColorArgs(args);
  const system = names.find(name => NAMES.includes(name));
  if (system != null) {
    return {system};
  }
  if (__DEV__ && fallback == null) {
    console.warn(
      `PlatformColor: there's no color called ${names.join(' or ')}, so it's transparent. ` +
        `Desktops have ${NAMES.join(' and ')}.`,
    );
  }
  return fallback ?? 'transparent';
}

// These two decide what's a color among objects.
export const normalizeColorObject = color => ('system' in color ? color : null);
export const processColorObject = color => color;
