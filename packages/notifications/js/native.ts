import {TurboModuleRegistry, type TurboModule} from 'react-native';

interface Shown {
  identifier: string;
  title: string;
  body: string;
  image: string | null;
  sound: boolean | null;
  urgency: 'low' | 'normal' | 'critical';
  json: string;
}

interface Spec extends TurboModule {
  isSupported(): boolean;
  show(notification: Shown): Promise<void>;
  dismiss(identifier: string): Promise<void>;
  dismissAll(): Promise<void>;
  /** The `json` of each. */
  presented(): Promise<string[]>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneNotifications');
