import {TurboModuleRegistry, type TurboModule} from 'react-native';

export interface Outcome<T> {
  value: T | null;
  error: {code: string; message: string} | null;
}

interface Spec extends TurboModule {
  isAvailable(): Promise<boolean>;
  get(key: string): Promise<Outcome<string>>;
  set(key: string, value: string): Promise<Outcome<null>>;
  delete(key: string): Promise<Outcome<null>>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneSecureStore');
