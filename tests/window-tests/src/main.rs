//! Opens one of the apps the tests use, given its bundle and its name.

use std::{env, error::Error, fs::File, io::Write, path::Path, thread, time::Duration};

use serde::Deserialize;
use serde_json::json;
use thinpane::{
    App, Background, TitleBar,
    native::{
        self, Component, Context, Module, Native, Nested, View,
        anyrender::{AntiAliasing, PaintScene, Scene},
        kurbo::{Affine, Point, Size},
        peniko::{Color, Fill},
    },
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (Some(bundle), Some(app)) = (args.next(), args.next()) else {
        return Err("pass the path of the bundle and the name of the app".into());
    };
    // For tests of what apps don't share.
    let id = env::var("APP_ID").unwrap_or_else(|_| "org.thinpane.window-tests".to_owned());
    let details = json!({"id": id, "name": app}).to_string();
    thinpane::run(&App {
        details: &details,
        title_bar: if app.starts_with("TitleBar") {
            TitleBar::Custom
        } else {
            TitleBar::default()
        },
        background: if app == "Background" {
            Background {
                light: 0xff0000,
                dark: 0x0000ff,
            }
        } else {
            Background::default()
        },
        component: &app,
        bundle: Some(Path::new(&bundle)),
        fonts: &[Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/app/fonts/Cantarell-Bold.otf"
        ))],
        native: &[
            native,
            thinpane_clipboard::native,
            thinpane_file_system::native,
            thinpane_notifications::native,
            thinpane_secure_store::native,
            thinpane_sqlite::native,
            thinpane_svg::native,
            thinpane_terminal::native,
        ],
        ..App::default()
    })
}

fn native() -> Native {
    Native {
        modules: vec![greetings(), notes(), server(), own("System"), own("Window")],
        components: vec![plot(), dot()],
    }
}

/// A native module of its own.
fn greetings() -> Module {
    Module::new("Greetings")
        .function("hello", |name: String| Ok(format!("Hello, {name}")))
        .task("goodbye", |name: String| Ok(format!("Goodbye, {name}")))
}

/// Has a name that apps are likely to choose, so modules of ours can't have it.
fn own(name: &'static str) -> Module {
    Module::new(name).function("name", move || Ok(format!("The app's {name}")))
}

/// Saves in the file of a test.
fn notes() -> Module {
    Module::new("Notes")
        .task("save", |text: String| {
            let mut file = File::create(env::var("NOTES")?)?;
            let (start, end) = text.split_at(text.len() / 2);
            file.write_all(start.as_bytes())?;
            thread::sleep(Duration::from_millis(500));
            Ok(file.write_all(end.as_bytes())?)
        })
        .task("never", || -> Result<(), native::Error> {
            loop {
                thread::park();
            }
        })
}

/// Tells apps where the server of a test is.
fn server() -> Module {
    Module::new("Server").function("address", || Ok(env::var("SERVER").ok()))
}

/// Shows the dots in it on a line, which starts with those of plots in it.
struct Plot;

fn plot() -> Component {
    #[derive(Deserialize)]
    struct Properties {}

    Component::view("Plot", |_: Properties| Plot)
}

#[derive(Deserialize)]
struct Dot {
    color: u32,
    size: f64,
}

fn dot() -> Component {
    Component::nested("Dot", |dot: Dot| dot)
}

fn dots(nested: &[Nested]) -> Vec<&Dot> {
    let (plots, dots): (Vec<_>, _) = nested
        .iter()
        .partition(|nested| nested.get::<Plot>().is_some());
    let inner = plots.into_iter().flat_map(|plot| dots_in(plot));
    inner
        .chain(dots.into_iter().filter_map(Nested::get))
        .collect()
}

fn dots_in(plot: &Nested) -> Vec<&Dot> {
    dots(&plot.nested)
}

impl View for Plot {
    fn draw(&self, context: &Context) -> Scene {
        let mut scene = Scene::new();
        let mut x = 0.0;
        for dot in dots(context.nested) {
            let [alpha, red, green, blue] = dot.color.to_be_bytes();
            let origin = Point::new(x, (context.size.height - dot.size) / 2.0);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(red, green, blue, alpha),
                None,
                &Size::new(dot.size, dot.size).to_rect().with_origin(origin),
                AntiAliasing::Enabled,
            );
            x += dot.size;
        }
        scene
    }
}
