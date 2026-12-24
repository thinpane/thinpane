// The app whose files a test edits while it runs.

import {AppRegistry} from 'react-native';

import Colors from './Colors';

AppRegistry.registerComponent('Refresh', () => () => <Colors first="#ff0000" />);
