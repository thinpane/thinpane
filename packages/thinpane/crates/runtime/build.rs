use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Finds an installed package the way Node does, as package managers put them in
/// different places.
fn find_package(name: &str, from: &Path) -> PathBuf {
    let script = format!("process.stdout.write(require.resolve('{name}/package.json'))");
    let node = Command::new("node")
        .args(["-e", &script])
        .current_dir(from)
        .output()
        .expect("failed to run Node");
    assert!(
        node.status.success(),
        "{name} is not installed:\n{}",
        String::from_utf8_lossy(&node.stderr),
    );
    let package = PathBuf::from(String::from_utf8(node.stdout).unwrap());
    package.parent().unwrap().to_owned()
}

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Some package managers link to the folder our dependencies are next to.
    let manifest_dir = dunce::canonicalize(manifest_dir).unwrap();
    let react_native = find_package("react-native", &manifest_dir);
    let codegen = find_package("@react-native/codegen", &manifest_dir);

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
    // Functions and lines are enough for backtraces, and the rest takes four times the space.
    let flags = "-O2 -gline-tables-only -DNDEBUG";
    // The debugger is only for those who work on an app.
    let can_debug = env::var("PROFILE").unwrap() == "debug";
    let build = cmake
        .generator("Ninja")
        .profile("RelWithDebInfo")
        .define("CMAKE_C_COMPILER", "clang")
        .define("CMAKE_CXX_COMPILER", "clang++")
        .define("CMAKE_C_FLAGS_RELWITHDEBINFO", flags)
        .define("CMAKE_CXX_FLAGS_RELWITHDEBINFO", flags)
        .define("REACT_NATIVE_DIR", react_native)
        .define("CODEGEN_DIR", codegen)
        .define(
            "REACT_NATIVE_DEBUG_OPTIMIZED",
            if can_debug { "ON" } else { "OFF" },
        )
        .define("BRIDGE_INCLUDE_DIR", out_dir.join("cxxbridge/include"))
        .build_target("thinpane")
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
