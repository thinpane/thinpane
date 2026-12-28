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
modules: &[svg::module],
```

Then use `react-native-svg` as anywhere else.

## What works

- `Svg`, `G`, `Path`, `Rect`, `Circle`, `Ellipse`, `Line`, `Polygon` and `Polyline`, with all
  their attributes other than `filter`.
- `Defs`, `Use`, `Symbol`, `LinearGradient`, `RadialGradient`, `Pattern`, `ClipPath`, `Mask` and
  `Marker`.
- `Text` and `TSpan`, other than `inlineSize`. `react-native-svg` leaves out `textLength` and
  `lengthAdjust` everywhere.
- `Image`.
- `onPress` and the others for touches, which follow the outline of what's drawn.
- `getBBox`, `getCTM`, `getTotalLength` and the other methods that measure, but not `toDataURL`.
- `SvgXml`, `SvgUri` and the others that read files.

Other elements, like `TextPath`, `ForeignObject` and `Filter`, aren't shown, and log that they
aren't supported.
