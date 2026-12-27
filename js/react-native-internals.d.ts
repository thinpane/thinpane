// What we use of React Native that it has no types for.

declare module '#react-native/Libraries/ReactNative/AppContainer' {
  import type {ReactNode} from 'react';

  export default function AppContainer(props: {
    rootTag: number;
    children?: ReactNode;
  }): ReactNode;
}

declare module '#react-native/Libraries/Renderer/shims/ReactFabric' {
  import type {ReactNode, ReactPortal} from 'react';

  /** What the renderer knows a root view by. It has to stay the same object. */
  export interface Container {
    containerTag: number;
    publicInstance: null;
  }

  const ReactFabric: {
    createPortal(children: ReactNode, container: Container): ReactPortal;
  };
  export default ReactFabric;
}
