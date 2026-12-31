import {TurboModuleRegistry, type TurboModule} from 'react-native';

export type System = 'linux' | 'macos' | 'windows';

interface Spec extends TurboModule {
  get(): System;
}

/** The system that the app runs on. `Platform.OS` is `thinpane` on all of them. */
export const system = TurboModuleRegistry.getEnforcing<Spec>('ThinpaneSystem').get();
