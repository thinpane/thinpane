import type {ReactNode} from 'react';
import {View, type ViewProps} from 'react-native';

// Only native code knows it, not the types of `View`.
const area = {selectionArea: true};

/**
 * A view in which the mouse can select across several `Text`s that are `selectable`. Elsewhere,
 * each one is selected by itself.
 *
 * Texts are copied from top to bottom, with a line break between them, or a tab if they're side
 * by side.
 */
export function SelectionArea(props: ViewProps): ReactNode {
  return <View {...props} {...area} />;
}
