import {
  codegenNativeComponent,
  type CodegenTypes,
  type ColorValue,
  type ViewProps,
} from 'react-native';

interface NativeProps extends ViewProps {
  color: ColorValue;
  size: CodegenTypes.Double;
}

export default codegenNativeComponent<NativeProps>('Dot');
