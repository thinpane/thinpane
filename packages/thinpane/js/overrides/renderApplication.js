// Shows alerts next to the app.

import render from '#react-native/Libraries/ReactNative/renderApplication';

import AlertDialogs from './AlertDialog';

// So that an app that's rendered again keeps its state.
const roots = new WeakMap();

function withAlerts(App) {
  if (!roots.has(App)) {
    roots.set(App, props => (
      <>
        <App {...props} />
        <AlertDialogs />
      </>
    ));
  }
  return roots.get(App);
}

export default function renderApplication({RootComponent, ...options}) {
  // There's a second root in development mode, for errors.
  const Root = options.isLogBox ? RootComponent : withAlerts(RootComponent);
  render({...options, RootComponent: Root});
}
