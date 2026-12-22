# Patches

Fixes to upstream code, carried here until they land.

| Patch | Fix | Upstream |
|---|---|---|
| `react-native@0.89.1` | Two headers use fixed-width integers without including `<cstdint>`, which fails with GCC 16's standard library | Not proposed yet |
| `react-native@0.89.1` | Outside of Android and iOS, `transparent` is mistaken for no color, so transparent borders are black and gradients lose their transparent ends | Not proposed yet |
