// The app whose files a test edits while it runs.

import {AppRegistry} from 'react-native';

import Colors from './Colors';

const Refresh = () => <Colors first="#ff0000" />;

AppRegistry.registerComponent('Refresh', () => Refresh);
// The test app gives this one a custom title bar.
AppRegistry.registerComponent('TitleBarRefresh', () => Refresh);
