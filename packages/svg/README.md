# @thinpane/svg

Lets [`react-native-svg`](https://github.com/software-mansion/react-native-svg), and the many
icon packages that use it, work in [Thinpane](https://github.com/thinpane/thinpane) apps.

Install both, in the version of `react-native-svg` that this one is for:

```sh
npm install @thinpane/svg react-native-svg@15.16.2
```

Add it to `Cargo.toml`:

```toml
[dependencies]
svg = { package = "thinpane-svg", path = "node_modules/@thinpane/svg" }
```

And to `src/main.rs`:

```rust
components: &[svg::components],
```

Then use `react-native-svg` as anywhere else.

## What works

- `Svg`, `G`, `Path`, `Rect`, `Circle`, `Ellipse`, `Line`, `Polygon` and `Polyline`, with all
  their attributes other than `filter` and those for touches.
- `Defs`, `Use`, `Symbol`, `LinearGradient`, `RadialGradient`, `Pattern`, `ClipPath`, `Mask` and
  `Marker`.
- `SvgXml`, `SvgUri` and the others that read files.

Other elements aren't shown, and log that they aren't supported.
