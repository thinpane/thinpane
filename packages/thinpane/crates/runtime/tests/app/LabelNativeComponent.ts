import {codegenNativeComponent, type ColorValue, type ViewProps} from 'react-native';

interface NativeProps extends ViewProps {
  name?: string;
  color?: ColorValue;
}

export default codegenNativeComponent<NativeProps>('Label');
