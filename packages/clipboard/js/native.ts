import {TurboModuleRegistry, type TurboModule} from 'react-native';

interface Spec extends TurboModule {
  getText(): Promise<string>;
  getHtml(): Promise<string>;
  setText(text: string): Promise<void>;
  setHtml(html: string): Promise<void>;
  hasText(): Promise<boolean>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneClipboard');
