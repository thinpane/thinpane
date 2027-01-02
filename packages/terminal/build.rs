//! Links Ghostty's terminal, which comes with the package.

use std::{env, path::Path};

fn main() {
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("lib");
    let library = folder.join(format!("{arch}-{os}"));
    println!("cargo:rerun-if-changed={}", folder.display());
    assert!(
        library.is_dir(),
        "@thinpane/terminal has nothing for {os} on {arch} yet. In Thinpane's repository, \
         `packages/terminal/ghostty/build.sh` makes what it has."
    );
    println!("cargo:rustc-link-search=native={}", library.display());
    println!("cargo:rustc-link-lib=static=ghostty-vt");
}
