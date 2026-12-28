//! Makes an app from the template the way a user does, outside of this repository, and
//! opens it.
#![cfg(target_os = "linux")]

use std::{env, fs, path::Path, process::Command};

use test_compositor::App;

const SHAPE: &str = r##"<Svg width={20} height={20}>
        <Rect width={20} height={20} fill="#00ff00" />
      </Svg>
      <Button"##;
const SHAPE_COLOR: [u8; 3] = [0, 0xff, 0];
/// The color of `Button`.
const BUTTON: [u8; 3] = [0x1c, 0x71, 0xd8];

fn run(command: &mut Command) {
    let status = command.status().unwrap();
    assert!(status.success(), "{command:?} failed");
}

/// As its README says.
fn add_svg(app: &Path) {
    let replace = |file: &str, old: &str, new: &str| {
        let file = app.join(file);
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains(old), "{} has no {old}", file.display());
        fs::write(&file, content.replacen(old, new, 1)).unwrap();
    };
    replace(
        "Cargo.toml",
        "[dependencies]",
        "[dependencies]\nsvg = { package = \"thinpane-svg\", path = \"node_modules/@thinpane/svg\" }",
    );
    replace(
        "src/main.rs",
        "components: &[]",
        "components: &[svg::components]",
    );
    replace("src/main.rs", "modules: &[]", "modules: &[svg::module]");
    replace(
        "App.tsx",
        "import",
        "import {Rect, Svg} from 'react-native-svg';\nimport",
    );
    replace("App.tsx", "<Button", SHAPE);
}

#[test]
#[ignore = "takes minutes, as it compiles React Native again"]
fn opens() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let outputs = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // Inside the repository, it would find our packages.
    let folder = env::temp_dir().join("thinpane-template");
    let app = folder.join("some-app");
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir(&folder).unwrap();

    for package in [".", "./packages/svg"] {
        run(Command::new("npm")
            .current_dir(&repository)
            .args(["pack", package, "--pack-destination"])
            .arg(&folder));
    }
    run(Command::new("node")
        .arg(repository.join("create-thinpane/index.js"))
        .arg(&app)
        .arg("--no-install"));
    // It isn't published yet.
    run(Command::new("npm")
        .current_dir(&app)
        .arg("install")
        .args(["thinpane-0.0.0.tgz", "thinpane-svg-0.0.0.tgz"].map(|name| folder.join(name)))
        .arg("react-native-svg@15.16.2"));
    add_svg(&app);
    run(Command::new("npx").current_dir(&app).arg("tsc"));

    // Kept, so that the next time is faster.
    let target = outputs.join("template");
    run(Command::new("cargo")
        .current_dir(&app)
        .arg("build")
        .env("CARGO_TARGET_DIR", &target));

    let mut start = Command::new("npm");
    start
        .current_dir(&app)
        .arg("start")
        .env("CARGO_TARGET_DIR", &target);
    let mut window = App::launch(start, 800, 600, 1.0);
    window
        .wait_for(|picture| {
            let middle = picture.width() / 2;
            [BUTTON, SHAPE_COLOR]
                .iter()
                .all(|color| (0..picture.height()).any(|y| picture.pixel(middle, y) == *color))
        })
        .save(&outputs.join("template.png"));
    assert_eq!(window.id().as_deref(), Some("com.example.some-app"));
    assert!(window.close().success());
    fs::remove_dir_all(&folder).unwrap();
}
