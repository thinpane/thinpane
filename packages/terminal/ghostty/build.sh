#!/bin/sh
# Builds Ghostty's terminal as the static libraries that the package has for Linux, in `lib`. It needs
# Zig and bindgen, which only those who work on the package have to have.
set -eu

version=1.1.0
source=e6bc7f1299b57c74c61fbf8d8a05cc102974d0a848731dae568bb7a362eee570
dependencies=a4165a3ad16193a0740eb77d1b1379d43cfd90f42d42a89bf74ce21794eb5ac8
# What the package has no use for. Images aren't shown, and programs could fill the memory with them.
features=-snapshot,-search,-glyph_protocol,-kitty_graphics

package=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

download() {
    curl -fsSL -o "$work/$1.tar.gz" \
        "https://release.files.ghostty.org/libghostty-vt/$version/$1.tar.gz"
    echo "$2  $work/$1.tar.gz" | sha256sum --check --quiet
    tar -xzf "$work/$1.tar.gz" -C "$work"
}
download "libghostty-vt-$version" "$source"
download "libghostty-vt-$version-deps" "$dependencies"

cd "$work/libghostty-vt-$version"
build() {
    zig build --system "$work/libghostty-vt-$version-deps" --prefix "$work/$1" \
        --cache-dir "$work/$1-cache" -Dtarget="$1-linux-gnu.2.31" -Dcpu=baseline \
        -Doptimize=ReleaseFast -Dstrip=true -Dvt-features="$features"
}
build aarch64 &
build x86_64
wait $!
for arch in x86_64 aarch64; do
    mkdir -p "$package/lib/$arch-linux"
    cp "$work/$arch/lib/libghostty-vt.a" "$package/lib/$arch-linux/"
done
cp LICENSE "$package/licenses/Ghostty.txt"

# What's in it, for Rust.
bindgen --no-layout-tests --no-doc-comments --default-enum-style consts --no-prepend-enum-name \
    --allowlist-item '[Gg](hostty|HOSTTY).*' \
    --rust-edition 2024 --rust-target 1.96 \
    -o "$package/lib/bindings.rs" "$work/x86_64/include/ghostty/vt.h" \
    -- -I"$work/x86_64/include"
