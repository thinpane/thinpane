use std::{env, fs, path::PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let react_native = manifest_dir.join("../../node_modules/react-native");
    assert!(
        react_native.exists(),
        "React Native is not installed. Run `pnpm install` first."
    );

    for path in ["cpp", "src/lib.rs", "../../pnpm-lock.yaml"] {
        println!("cargo:rerun-if-changed={path}");
    }

    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    let (cc, cxx) = if windows {
        ("clang-cl", "clang-cl")
    } else {
        ("clang", "clang++")
    };

    // Also writes the bridge's generated header, which the CMake build includes.
    cxx_build::bridge("src/lib.rs")
        .compiler(cxx)
        .include("cpp")
        .std("c++20")
        .compile("runtime-bridge");

    // Rust always links the release C runtime on Windows, and debug builds of
    // Hermes are too slow to be useful, so C++ is optimized in every profile.
    let build = cmake::Config::new("cpp")
        .generator("Ninja")
        .profile("RelWithDebInfo")
        .define("CMAKE_C_COMPILER", cc)
        .define("CMAKE_CXX_COMPILER", cxx)
        .define("REACT_NATIVE_DIR", react_native.canonicalize().unwrap())
        .define("BRIDGE_INCLUDE_DIR", out_dir.join("cxxbridge/include"))
        .build_target("host")
        .build()
        .join("build");

    // CMake knows where each static library ends up, so it writes the list.
    let libraries = fs::read_to_string(build.join("libraries.txt")).unwrap();
    for library in libraries.lines().map(PathBuf::from) {
        let directory = library.parent().unwrap().display();
        let name = library.file_stem().unwrap().to_str().unwrap();
        let name = if windows {
            name
        } else {
            name.strip_prefix("lib").unwrap()
        };
        println!("cargo:rustc-link-search=native={directory}");
        println!("cargo:rustc-link-lib=static={name}");
    }

    // Hermes uses the system's Unicode library.
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => println!("cargo:rustc-link-lib=framework=CoreFoundation"),
        "windows" => println!("cargo:rustc-link-lib=icu"),
        _ => {
            for name in ["icuuc", "icui18n", "icudata"] {
                println!("cargo:rustc-link-lib={name}");
            }
        }
    }
}
