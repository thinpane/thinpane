import useMainDimensions from '#react-native/Libraries/Utilities/useWindowDimensions';

import {useOwnDimensions} from '../open-windows';

/** The size of the window that the component is in. */
export default function useWindowDimensions() {
  const main = useMainDimensions();
  return useOwnDimensions() ?? main;
}
