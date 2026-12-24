// Shown as a plain view for now, which the host reports.

import TextInputState from '#react-native/Libraries/Components/TextInput/TextInputState';
import {get} from '#react-native/Libraries/NativeComponent/NativeComponentRegistry';
import useMergeRefs from '#react-native/Libraries/Utilities/useMergeRefs';

const NativeTextInput = get('TextInput', () => ({
  uiViewClassName: 'TextInput',
  validAttributes: {},
}));

// What apps call besides the methods all views have.
function addMethods(instance) {
  Object.assign(instance, {
    clear() {},
    isFocused: () => false,
    setSelection() {},
  });
}

function TextInput({ref, ...props}) {
  return <NativeTextInput {...props} ref={useMergeRefs(addMethods, ref)} />;
}

TextInput.State = {
  blurTextInput: TextInputState.blurTextInput,
  currentlyFocusedField: TextInputState.currentlyFocusedField,
  currentlyFocusedInput: TextInputState.currentlyFocusedInput,
  focusTextInput: TextInputState.focusTextInput,
};

export default TextInput;
