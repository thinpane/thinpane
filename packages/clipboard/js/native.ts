import {TurboModuleRegistry, type TurboModule} from 'react-native';

interface Spec extends TurboModule {
  getText(): Promise<string>;
  getHtml(): Promise<string>;
  setText(text: string): Promise<void>;
  setHtml(html: string): Promise<void>;
  hasText(): Promise<boolean>;
  getImage(
    format: 'png' | 'jpeg',
    quality: number,
  ): Promise<{data: string; size: {width: number; height: number}} | null>;
  setImage(base64: string): Promise<void>;
  hasImage(): Promise<boolean>;
  getFiles(): Promise<string[]>;
  setFiles(uris: string[]): Promise<void>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneClipboard');
