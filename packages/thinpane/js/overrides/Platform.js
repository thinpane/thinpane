import {version} from '#react-native/Libraries/Core/ReactNativeVersion';
import {get} from '#react-native/Libraries/TurboModule/TurboModuleRegistry';

const OS = 'thinpane';
// While `thinpane drive` uses the app. React Native shows no warnings over it then.
const isTesting = __DEV__ && get('ThinpaneSystem')?.isTesting() === true;

const Platform = {
  OS,
  constants: {
    isTesting,
    reactNativeVersion: version,
  },
  isPad: false,
  isTV: false,
  isVision: false,
  isTesting,
  isDisableAnimations: false,
  select(spec) {
    if (OS in spec) {
      return spec[OS];
    }
    return 'native' in spec ? spec.native : spec.default;
  },
};

export default Platform;
