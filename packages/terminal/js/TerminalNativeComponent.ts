import {
  codegenNativeComponent,
  type CodegenTypes,
  type ColorValue,
  type ViewProps,
} from 'react-native';

export interface NativeProps extends ViewProps {
  terminal: CodegenTypes.Int32;
  fontFamily: string;
  fontSize: CodegenTypes.Double;
  lineHeight: CodegenTypes.Double;
  hasLinks: boolean;
  textColor: ColorValue;
  background: ColorValue;
  cursor?: ColorValue;
  cursorText?: ColorValue;
  selection: ColorValue;
  palette: ReadonlyArray<ColorValue>;
}

export default codegenNativeComponent<NativeProps>('ThinpaneTerminal');
