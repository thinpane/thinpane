use std::{env, fs, path::PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let node_modules = manifest_dir.join("../../node_modules");
    assert!(
        node_modules.exists(),
        "React Native is not installed. Run `pnpm install` first."
    );
    let react_native = dunce::canonicalize(node_modules.join("react-native")).unwrap();
    let codegen = dunce::canonicalize(node_modules.join("@react-native/codegen")).unwrap();

    for path in [
        "cpp",
        "src/bridge.rs",
        "../../patches/hermes.patch",
        "../../patches/react-native.patch",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let package = react_native.join("package.json");
    println!("cargo:rerun-if-changed={}", package.display());

    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";

    // Also writes the bridge's generated header, which the CMake build includes.
    let mut bridge = cxx_build::bridge("src/bridge.rs");
    bridge.compiler("clang++").include("cpp").std("c++20");
    if windows {
        // Clang links the static C runtime by default, and Rust the shared one.
        bridge.flag("-fms-runtime-lib=dll");
    }
    bridge.compile("runtime-bridge");

    // Rust always links the release C runtime on Windows, and debug builds of
    // Hermes are too slow to be useful, so C++ is optimized in every profile.
    let mut cmake = cmake::Config::new("cpp");
    if windows {
        // Otherwise it passes the flags of MSVC, and assembles with it.
        let compiler = |name: &str| cc::Build::new().compiler(name).clone();
        cmake
            .init_c_cfg(compiler("clang"))
            .init_cxx_cfg(compiler("clang++"));
    }
    // The debugger is only for those who work on an app.
    let can_debug = env::var("PROFILE").unwrap() == "debug";
    let build = cmake
        .generator("Ninja")
        .profile("RelWithDebInfo")
        .define("CMAKE_C_COMPILER", "clang")
        .define("CMAKE_CXX_COMPILER", "clang++")
        .define("REACT_NATIVE_DIR", react_native)
        .define("CODEGEN_DIR", codegen)
        .define(
            "REACT_NATIVE_DEBUG_OPTIMIZED",
            if can_debug { "ON" } else { "OFF" },
        )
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
        "macos" => {
            for name in ["CoreFoundation", "Foundation"] {
                println!("cargo:rustc-link-lib=framework={name}");
            }
        }
        "windows" => {
            // Its profiler needs precise timers.
            for name in ["icu", "winmm"] {
                println!("cargo:rustc-link-lib={name}");
            }
        }
        _ => {
            // React Native's feature flags use 16-byte atomics, which Clang leaves
            // to a library.
            for name in ["icuuc", "icui18n", "icudata", "atomic"] {
                println!("cargo:rustc-link-lib={name}");
            }
        }
    }
}
