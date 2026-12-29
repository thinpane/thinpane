---
title: SVG
description: Use react-native-svg, and the icon packages built on it.
---

`@thinpane/svg` makes [`react-native-svg`](https://github.com/software-mansion/react-native-svg)
work, and with it the many icon packages that use it. Install both, in the version that it's for:

```sh
npm install @thinpane/svg react-native-svg@15.16.2
```

Add its Rust part to `Cargo.toml`:

```toml title="Cargo.toml"
[dependencies]
svg = { package = "thinpane-svg", path = "node_modules/@thinpane/svg" }
```

And to the app in `src/main.rs`:

```rust
native: &[svg::native],
```

Then use it as on phones:

```tsx title="App.tsx"
import {Circle, Svg} from 'react-native-svg';

export default function App() {
  return (
    <Svg width={100} height={100} viewBox="0 0 10 10">
      <Circle cx={5} cy={5} r={4} fill="tomato" />
    </Svg>
  );
}
```

Shapes, gradients, masks, patterns, text and images work. Filters, `TextPath`, `ForeignObject`
and `toDataURL` don't. There's a
[full list](https://github.com/thinpane/thinpane/tree/main/packages/svg#what-works).
