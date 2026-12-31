use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let target = env::var("TARGET").expect("Cargo sets it");
    println!("cargo::rustc-env=TARGET={target}");
}
