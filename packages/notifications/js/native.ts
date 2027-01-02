import {TurboModuleRegistry, type EventSubscription, type TurboModule} from 'react-native';

interface Shown {
  identifier: string;
  title: string;
  body: string;
  image: string | null;
  sound: boolean | null;
  urgency: 'low' | 'normal' | 'critical';
  buttons: {identifier: string; title: string; opensApp: boolean}[];
  json: string;
}

interface Spec extends TurboModule {
  /** The button is null if the user clicked elsewhere. */
  readonly onResponse: (
    listener: (response: [json: string, button: string | null]) => void,
  ) => EventSubscription;
  isSupported(): boolean;
  show(notification: Shown): Promise<void>;
  dismiss(identifier: string): Promise<void>;
  dismissAll(): Promise<void>;
  /** The `json` of each. */
  presented(): Promise<string[]>;
}

export default TurboModuleRegistry.getEnforcing<Spec>('ThinpaneNotifications');
