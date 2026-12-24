import {version} from '#react-native/Libraries/Core/ReactNativeVersion';

const OS = 'thinpane';

const Platform = {
  OS,
  constants: {
    isTesting: false,
    reactNativeVersion: version,
  },
  isPad: false,
  isTV: false,
  isVision: false,
  isTesting: false,
  isDisableAnimations: false,
  select(spec) {
    if (OS in spec) {
      return spec[OS];
    }
    return 'native' in spec ? spec.native : spec.default;
  },
};

export default Platform;
