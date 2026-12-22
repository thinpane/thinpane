//! Runs a React app without a window, and checks the operations it produces.

use std::{
    collections::HashMap,
    fs,
    path::Path,
    process::Command,
    sync::{
        LazyLock,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use runtime::{
    CornerRadius, Delegate, Frame, JsError, LogLevel, MountOperation, ROOT_TAG, Runtime, TextRun,
    ViewData, WindowMetrics,
};

const WINDOW: WindowMetrics = WindowMetrics {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};

/// The app, bundled by Metro.
static BUNDLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("app.js");
    let output = Command::new("node")
        .current_dir(&root)
        .args(["node_modules/metro/src/cli.js", "build"])
        .args([
            "crates/runtime/tests/app/index.js",
            "--platform",
            "thinpane",
        ])
        .args(["--config", "metro.config.js", "--out"])
        .arg(&bundle)
        .output()
        .expect("failed to run Metro");
    assert!(
        output.status.success(),
        "Metro failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    fs::read(bundle).unwrap()
});

#[derive(Debug)]
enum Event {
    Log(String),
    Error(JsError),
    TransactionReady,
}

struct Recorder(Sender<Event>);

impl Delegate for Recorder {
    fn log(&self, _: LogLevel, message: String) {
        let _ = self.0.send(Event::Log(message));
    }

    fn error(&self, error: JsError) {
        let _ = self.0.send(Event::Error(error));
    }

    fn transaction_ready(&self) {
        let _ = self.0.send(Event::TransactionReady);
    }
}

#[derive(Debug, Default)]
struct Node {
    view: Option<ViewData>,
    parent: Option<i32>,
    children: Vec<i32>,
}

/// Applies operations the way a host does, checking that each makes sense.
#[derive(Debug)]
struct Tree(HashMap<i32, Node>);

impl Tree {
    fn new() -> Self {
        Self(HashMap::from([(ROOT_TAG, Node::default())]))
    }

    fn node(&mut self, tag: i32) -> &mut Node {
        self.0.get_mut(&tag).expect("no such view")
    }

    fn apply(&mut self, operation: &MountOperation) {
        match operation {
            MountOperation::Create { tag } => {
                assert!(self.0.insert(*tag, Node::default()).is_none());
            }
            MountOperation::Delete { tag } => {
                let node = self.0.remove(tag).expect("no such view");
                assert_eq!(node.parent, None);
            }
            MountOperation::Insert {
                tag,
                parent,
                index,
                view,
            } => {
                self.node(*parent).children.insert(*index, *tag);
                let node = self.node(*tag);
                assert_eq!(node.parent.replace(*parent), None);
                node.view = Some(view.clone());
            }
            MountOperation::Remove { tag, parent, index } => {
                assert_eq!(self.node(*parent).children.remove(*index), *tag);
                assert_eq!(self.node(*tag).parent.take(), Some(*parent));
            }
            MountOperation::Update { tag, view } => self.node(*tag).view = Some(view.clone()),
        }
    }

    /// The root's children. Fabric leaves out the levels that drawing doesn't
    /// need, so these are all the app's views, from back to front.
    fn views(&self) -> Vec<&ViewData> {
        let children = self.0[&ROOT_TAG].children.iter();
        children
            .map(|child| self.0[child].view.as_ref().unwrap())
            .collect()
    }
}

struct App {
    runtime: Runtime,
    events: Receiver<Event>,
    tree: Tree,
}

impl App {
    fn load() -> Self {
        let (sender, events) = channel();
        let runtime = Runtime::new(Recorder(sender), WINDOW);
        runtime.load_script(&BUNDLE, "app.js");
        Self {
            runtime,
            events,
            tree: Tree::new(),
        }
    }

    fn start() -> Self {
        let app = Self::load();
        app.runtime.start_app("App");
        app
    }

    fn run(&self, script: &str) {
        self.runtime.load_script(script.as_bytes(), "test.js");
    }

    /// Applies transactions until `done`, and returns the operations of the last.
    fn update_until(&mut self, done: impl Fn(&Tree) -> bool) -> Vec<MountOperation> {
        loop {
            match self.next() {
                Event::TransactionReady => {
                    let operations = self.runtime.take_transaction();
                    for operation in &operations {
                        self.tree.apply(operation);
                    }
                    if done(&self.tree) {
                        return operations;
                    }
                }
                Event::Log(_) => {}
                Event::Error(error) => panic!("{error:?}"),
            }
        }
    }

    fn next(&self) -> Event {
        self.events
            .recv_timeout(Duration::from_secs(10))
            .expect("nothing happened")
    }
}

fn is_mounted(tree: &Tree) -> bool {
    !tree.views().is_empty()
}

#[test]
fn mounts_laid_out_views() {
    let mut app = App::start();
    app.update_until(is_mounted);

    let [container, box_, text] = app.tree.views()[..] else {
        panic!("{:?}", app.tree);
    };
    assert_eq!(
        container.frame,
        Frame {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0
        }
    );
    assert_eq!(container.background_color, 0xffff_ffff);
    assert_eq!(container.opacity, 1.0);

    assert_eq!(
        box_.frame,
        Frame {
            x: 10.0,
            y: 10.0,
            width: 190.0,
            height: 40.0
        }
    );
    assert_eq!(box_.background_color, 0xff1f_6feb);
    assert_eq!(box_.opacity, 0.5);
    let radius = |radius| CornerRadius {
        horizontal: radius,
        vertical: radius,
    };
    assert_eq!(box_.corner_radii.top_left, radius(4.0));
    assert_eq!(box_.corner_radii.bottom_right, radius(8.0));

    assert_eq!(text.frame.y, 50.0);
    assert_eq!(
        text.text,
        [
            TextRun {
                text: "Count: ".into(),
                font_size: 20.0,
                color: 0xff00_0000
            },
            TextRun {
                text: "0".into(),
                font_size: 24.0,
                color: 0xffff_0000
            },
        ]
    );
}

#[test]
fn updates_only_what_changed() {
    let mut app = App::start();
    app.update_until(is_mounted);

    app.run("setCount(1)");
    let operations = app.update_until(|_| true);
    let [MountOperation::Update { view, .. }] = &operations[..] else {
        panic!("{operations:?}");
    };
    assert_eq!(view.text[1].text, "1");

    app.run("setCount(2)");
    app.update_until(|tree| tree.views().len() == 4);
    assert_eq!(app.tree.views()[3].background_color, 0xff00_00ff);

    app.run("setCount(0)");
    app.update_until(|tree| tree.views().len() == 3);
    assert_eq!(app.tree.views()[2].text[1].text, "0");
}

#[test]
fn lays_out_again_when_resized() {
    let mut app = App::start();
    app.update_until(is_mounted);

    app.runtime.resize(WindowMetrics {
        width: 100.0,
        ..WINDOW
    });
    // `useWindowDimensions` renders the last view.
    app.update_until(|tree| tree.views().len() == 4 && tree.views()[0].frame.width == 100.0);
    assert_eq!(app.tree.views()[1].frame.width, 40.0);
    assert_eq!(app.tree.views()[3].background_color, 0xff00_8000);
}

#[test]
fn sends_events_to_components() {
    let app = App::start();
    loop {
        match app.next() {
            Event::Log(message) if message == "laid out 400 wide" => break,
            Event::Error(error) => panic!("{error:?}"),
            _ => {}
        }
    }
}

#[test]
fn reports_errors_from_components() {
    let app = App::load();
    app.runtime.start_app("Broken");
    loop {
        if let Event::Error(error) = app.next() {
            assert!(error.message.contains("broken component"), "{error:?}");
            break;
        }
    }
}

#[test]
fn stops_before_the_app_is_mounted() {
    drop(App::start());
}
