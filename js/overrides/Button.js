import {useState} from 'react';
import {Pressable, StyleSheet, Text, View} from 'react-native';

export default function Button({
  title,
  color,
  disabled,
  accessibilityState,
  importantForAccessibility,
  ...props
}) {
  if (typeof title !== 'string') {
    throw new Error('The title prop of a Button must be a string');
  }
  return (
    <FilledButton
      {...props}
      title={title}
      color={color ?? ACCENT}
      disabled={disabled ?? props['aria-disabled'] ?? accessibilityState?.disabled}
      accessibilityState={accessibilityState}
      // Its text would still be there otherwise.
      importantForAccessibility={
        importantForAccessibility === 'no' ? 'no-hide-descendants' : importantForAccessibility
      }
    />
  );
}

/** The look of `Button`, which alerts have more colors of. */
export function FilledButton({
  title,
  color,
  textColor = '#ffffff',
  shade = '#000000',
  disabled,
  style,
  ...props
}) {
  const [isHovered, setIsHovered] = useState(false);
  return (
    <Pressable
      {...props}
      accessibilityRole="button"
      disabled={disabled}
      onHoverIn={() => setIsHovered(true)}
      onHoverOut={() => setIsHovered(false)}
      style={[styles.button, {backgroundColor: color}, disabled && styles.disabled, style]}>
      {({pressed}) => (
        <>
          {(pressed || isHovered) && !disabled && (
            <View
              style={[
                StyleSheet.absoluteFill,
                {backgroundColor: shade, opacity: pressed ? 0.2 : 0.08},
              ]}
            />
          )}
          <Text style={[styles.text, {color: textColor}]}>{title}</Text>
        </>
      )}
    </Pressable>
  );
}

export const ACCENT = '#1c71d8';

const styles = StyleSheet.create({
  button: {
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 12,
    paddingVertical: 9,
    borderRadius: 8,
    overflow: 'hidden',
  },
  disabled: {opacity: 0.5},
  text: {fontSize: 14, fontWeight: 'bold', textAlign: 'center'},
});
