//! Runs a React app without a window, and checks the operations it produces.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::Path,
    sync::{
        Arc, LazyLock,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread,
    time::Duration,
};

use anyrender::{Paint, Scene, recording::RenderCommand};
use peniko::{Color, kurbo::Affine};
use serde::{Deserialize, Serialize};
use thinpane_native::{Bytes, Component, Emitter, Module, Native, Nested};
use thinpane_runtime::{
    BorderStyle, CacheMode, ClipboardRequest, ColorScheme, CornerRadius, Cursor, Delegate, Edges,
    Frame, HttpHeader, Image, ImageRequest, ImageSource, JsError, KeyPress, LayoutDirection,
    LinkRequest, LogLevel, ModalAnimation, Modifiers, MountOperation, Offset, PointerAction,
    PointerEvent, PointerEvents, Preferences, ROOT_TAG, ResizeMode, Runtime, ScrollPhase,
    ShortcutOptions, SubmitBehavior, TextInput, TextInputEvent, TextInputEventKind, Touch,
    TouchPhase, Transform, ViewData, WindowMetrics, WindowRequest,
};
use thinpane_text::TextLayout;

const WINDOW: WindowMetrics = WindowMetrics {
    width: 400.0,
    height: 300.0,
    screen_width: 800.0,
    screen_height: 600.0,
    scale: 1.0,
    font_scale: 1.0,
    direction: LayoutDirection::LeftToRight,
};

const PREFERENCES: Preferences = Preferences {
    color_scheme: ColorScheme::Light,
    reduced_motion: false,
    high_contrast: false,
    accent_color: 0xff12_3456,
    accent_text_color: 0xffff_ffff,
};

/// The app, bundled by Metro.
static BUNDLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("app.bundle");
    test_bundle::bundle(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        "crates/runtime/tests/app/index.js",
        &bundle,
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

    fn transaction_ready(&self, _: i32) {
        let _ = self.0.send(Event::TransactionReady);
    }

    fn frame_requested(&self) {}

    fn finished(&self) {}

    fn image_requested(&self, _: ImageRequest) {
        unreachable!("no app here asks for one");
    }

    fn color_scheme_chosen(&self, color_scheme: Option<ColorScheme>) {
        let _ = self.0.send(Event::Log(format!("chose {color_scheme:?}")));
    }

    fn announcement_requested(&self, text: String, is_urgent: bool) {
        let urgency = if is_urgent { " at once" } else { "" };
        let _ = self
            .0
            .send(Event::Log(format!("announced {text}{urgency}")));
    }

    fn reload_requested(&self) {}

    fn errors_requested(&self) {}

    fn add_shortcut(&self, _: i32, _: i32, _: &str, _: ShortcutOptions) -> Result<(), String> {
        unreachable!("no app here asks for one");
    }

    fn remove_shortcut(&self, _: i32, _: i32) {}

    fn window_requested(&self, _: i32, _: WindowRequest) {}

    fn clipboard_requested(&self, request: ClipboardRequest) {
        match request {
            ClipboardRequest::Write(text) => {
                let _ = self.0.send(Event::Log(format!("copied {text}")));
            }
            ClipboardRequest::Share(_) => unreachable!("no app here has a list to select in"),
            ClipboardRequest::Read(promise) => promise.resolve("é👋"),
        }
    }

    fn link_requested(&self, request: LinkRequest) {
        let (kind, url, promise) = match request {
            LinkRequest::Open(url, promise) => ("open", url, promise),
            LinkRequest::Check(url, promise) => ("check", url, promise),
        };
        let _ = self.0.send(Event::Log(format!("asked to {kind} {url}")));
        promise.settle(if url == "broken:" {
            Err("it's broken".to_owned())
        } else {
            Ok(true)
        });
    }
}

#[derive(Debug)]
struct Text {
    area: Frame,
    layout: Arc<TextLayout>,
}

#[derive(Debug, Default)]
struct Node {
    view: Option<ViewData>,
    text: Option<Text>,
    image: Option<Image>,
    input: Option<TextInput>,
    parent: Option<i32>,
    children: Vec<i32>,
}

/// Applies operations the way a host does, checking that each makes sense.
#[derive(Debug)]
struct Tree {
    nodes: HashMap<i32, Node>,
    modals: HashMap<i32, ModalAnimation>,
    /// Operations that only do something in a host.
    commands: Vec<MountOperation>,
}

impl Tree {
    fn new() -> Self {
        Self {
            nodes: HashMap::from([(ROOT_TAG, Node::default())]),
            modals: HashMap::new(),
            commands: Vec::new(),
        }
    }

    fn node(&mut self, tag: i32) -> &mut Node {
        self.nodes.get_mut(&tag).expect("no such view")
    }

    fn apply(&mut self, operation: &MountOperation) {
        match operation {
            MountOperation::Create { tag } => {
                assert!(self.nodes.insert(*tag, Node::default()).is_none());
            }
            MountOperation::Delete { tag } => {
                let node = self.nodes.remove(tag).expect("no such view");
                assert_eq!(node.parent, None);
                self.modals.remove(tag);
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
            MountOperation::SetElement { .. }
            | MountOperation::ScrollTo { .. }
            | MountOperation::ScrollToEnd { .. }
            | MountOperation::FlashScrollbars { .. }
            | MountOperation::Focus { .. }
            | MountOperation::Blur { .. }
            | MountOperation::PointTo { .. }
            | MountOperation::EditText { .. } => {
                self.commands.push(operation.clone());
            }
            // The window's tests check what it says.
            MountOperation::SetAccessibility { tag, .. } | MountOperation::SetLinks { tag, .. } => {
                self.node(*tag);
            }
            MountOperation::SetModal { tag, animation } => {
                self.node(*tag);
                self.modals.insert(*tag, *animation);
            }
            MountOperation::SetImage { tag, image } => {
                self.node(*tag).image = Some(image.clone());
            }
            MountOperation::SetTextInput { tag, input, .. } => {
                self.node(*tag).input = Some((**input).clone());
            }
            MountOperation::SetText {
                tag, area, layout, ..
            } => {
                self.node(*tag).text = Some(Text {
                    area: *area,
                    layout: layout.clone(),
                });
            }
        }
    }

    /// The root's children. Fabric leaves out the levels that drawing doesn't
    /// need, so these are all the app's views, from back to front.
    fn views(&self) -> Vec<&ViewData> {
        let children = self.nodes[&ROOT_TAG].children.iter();
        children
            .map(|child| self.nodes[child].view.as_ref().unwrap())
            .collect()
    }

    fn tag(&self, index: usize) -> i32 {
        self.nodes[&ROOT_TAG].children[index]
    }

    fn text(&self, index: usize) -> &Text {
        self.nodes[&self.tag(index)].text.as_ref().unwrap()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    first_name: String,
    age: Option<u8>,
    friends: Vec<Person>,
    notes: BTreeMap<String, f64>,
}

/// One an app could have.
fn test_module() -> Module {
    let numbers = Emitter::new();
    Module::new("Test")
        .event("onNumber", &numbers)
        .task("count", move |to: u32| {
            for number in 1..=to {
                numbers.emit(number)?;
            }
            Ok(())
        })
        .function("reverse", |data: Bytes| {
            Ok(data.iter().rev().copied().collect::<Bytes>())
        })
        .function("birthday", |mut person: Person| {
            person.age = person.age.map(|age| age + 1);
            Ok(person)
        })
        .function("fail", || -> Result<(), _> { Err("no 👋".into()) })
        .task("wait", |wait: u64, text: String| {
            thread::sleep(Duration::from_millis(wait));
            Ok(text)
        })
        .task("panic", |reason: String| -> Result<(), _> {
            panic!("{reason}")
        })
}

/// The host has the module with them.
fn system_words() -> Module {
    let words = BTreeMap::from([("ok", "OK"), ("cancel", "Cancel")]);
    Module::new("ThinpaneWords").function("getConstants", move || Ok(words.clone()))
}

/// One that's only its name and its color.
fn test_components() -> Vec<Component> {
    #[derive(Deserialize)]
    struct Label {
        name: String,
        #[serde(default)]
        color: u32,
    }

    vec![Component::nested("Label", |label: Label| {
        format!("{} {:x}", label.name, label.color)
    })]
}

struct App {
    runtime: Runtime,
    events: Receiver<Event>,
    tree: Tree,
}

impl App {
    fn load() -> Self {
        Self::load_in(WINDOW)
    }

    fn load_in(window: WindowMetrics) -> Self {
        Self::load_with(window, test_module())
    }

    fn load_with(window: WindowMetrics, module: Module) -> Self {
        let (sender, events) = channel();
        let runtime = Runtime::new(
            Recorder(sender),
            Arc::default(),
            &[],
            window,
            PREFERENCES,
            Native {
                modules: vec![module, system_words()],
                components: test_components(),
            },
            None,
        );
        runtime.load_script(BUNDLE.as_slice(), "file:///app/index.js");
        Self {
            runtime,
            events,
            tree: Tree::new(),
        }
    }

    fn start(name: &str) -> Self {
        let app = Self::load();
        app.runtime.start_app(name);
        app
    }

    fn touch(&self, phase: TouchPhase, target: i32) {
        self.touch_at(phase, target, 5.0, 6.0);
    }

    fn touch_at(&self, phase: TouchPhase, target: i32, local_x: f32, local_y: f32) {
        self.runtime.touch(Touch {
            phase,
            finger: 0,
            target,
            x: local_x + 1.0,
            y: local_y + 1.0,
            local_x,
            local_y,
        });
    }

    /// Applies transactions until the message is logged, and returns all that
    /// were.
    fn log_until(&mut self, last: &str) -> Vec<String> {
        let mut log = Vec::new();
        loop {
            match self.next() {
                Event::TransactionReady => {
                    for operation in self.runtime.take_transaction(ROOT_TAG) {
                        self.tree.apply(&operation);
                    }
                }
                Event::Log(message) => {
                    let done = message == last;
                    log.push(message);
                    if done {
                        return log;
                    }
                }
                Event::Error(error) => panic!("{error:?}"),
            }
        }
    }

    fn run(&self, script: &str) {
        self.runtime.load_script(script.to_owned(), "test.js");
    }

    /// Applies transactions until `done`, and returns the operations of the last.
    fn update_until(&mut self, done: impl Fn(&Tree) -> bool) -> Vec<MountOperation> {
        loop {
            match self.next() {
                Event::TransactionReady => {
                    let operations = self.runtime.take_transaction(ROOT_TAG);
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
    let mut app = App::start("App");
    app.update_until(is_mounted);

    let [container, box_, text, label] = app.tree.views()[..] else {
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
    // Whole pixels, and at least one.
    assert_eq!(
        box_.border_widths,
        Edges {
            left: 2.0,
            top: 1.0,
            right: 2.0,
            bottom: 2.0
        }
    );
    assert_eq!(box_.border_colors.left, 0xff00_0000);
    assert_eq!(box_.border_colors.right, 0xffff_0000);
    assert_eq!(box_.border_style, BorderStyle::Solid);
    assert_eq!(box_.outline.width, 1.0);
    assert_eq!(box_.outline.style, BorderStyle::Dotted);
    assert!(box_.clips && !container.clips);
    // From its center, twice as large, and moved by a tenth of its width.
    assert_eq!(
        box_.transform,
        Transform {
            xx: 2.0,
            xy: 0.0,
            yx: 0.0,
            yy: 2.0,
            x0: 19.0 + 95.0,
            y0: 20.0
        }
    );
    assert!(!box_.hidden);

    // Stretched to the width of the container, and as tall as its text.
    let layout = &app.tree.text(2).layout;
    assert_eq!(layout.text(), "Count: 0");
    assert_eq!((text.frame.y, text.frame.width), (50.0, 380.0));
    assert_eq!(layout.width(), 380.0);
    assert!((24.0..48.0).contains(&layout.height()), "{layout:?}");
    assert_eq!(text.frame.height, layout.height());

    // As wide as its text, and its padding.
    let Text { area, layout } = app.tree.text(3);
    assert_eq!((area.x, area.y), (5.0, 5.0));
    assert_eq!((area.width, area.height), (layout.width(), layout.height()));
    assert_eq!(label.frame.y, text.frame.y + text.frame.height);
    assert_eq!(label.frame.width, layout.width() + 10.0);
    assert_eq!(label.frame.height, layout.height() + 10.0);
    assert!(layout.width() < 100.0);
}

#[test]
fn updates_only_what_changed() {
    let mut app = App::start("App");
    app.update_until(is_mounted);

    app.run("setCount(1)");
    let operations = app.update_until(|_| true);
    let [
        MountOperation::Update { tag, .. },
        MountOperation::SetText {
            tag: text_tag,
            layout,
            ..
        },
    ] = &operations[..]
    else {
        panic!("{operations:?}");
    };
    assert_eq!(tag, text_tag);
    assert_eq!(layout.text(), "Count: 1");

    app.run("setCount(2)");
    app.update_until(|tree| tree.views().len() == 5);
    assert_eq!(app.tree.views()[4].background_color, 0xff00_00ff);

    app.run("setCount(0)");
    app.update_until(|tree| tree.views().len() == 4);
    assert_eq!(app.tree.text(2).layout.text(), "Count: 0");
}

#[test]
fn cuts_text_with_too_many_lines() {
    let mut app = App::start("CutText");
    app.update_until(|tree| tree.views().len() == 5);
    let shown: Vec<_> = (0..5)
        .map(|index| app.tree.text(index).layout.text().to_owned())
        .collect();
    assert_eq!(shown, ["one…", "…three", "one…three", "one", "one\ntwo…"]);

    let heights: Vec<_> = app
        .tree
        .views()
        .iter()
        .map(|view| view.frame.height)
        .collect();
    assert_eq!(heights[..4], [20.0; 4]);
    assert_eq!(heights[4], 40.0);
}

#[test]
fn styles_parts_of_text() {
    let mut app = App::start("StyledText");
    app.update_until(|tree| tree.views().len() == 1);
    let layout = &app.tree.text(0).layout;
    assert_eq!(layout.text(), "ONE TWO");

    let mut scene = Scene::default();
    layout.draw(&mut scene, Affine::IDENTITY, None);
    let mut colors = Vec::new();
    let mut shadows = 0;
    for command in scene.commands {
        match command {
            RenderCommand::Fill(fill) => colors.push(fill.brush),
            RenderCommand::GlyphRun(run) => colors.push(run.brush),
            RenderCommand::PushLayer(_) => shadows += 1,
            _ => {}
        }
    }
    let solid = |r, g, b, a| Paint::Solid(Color::from_rgba8(r, g, b, 255).multiply_alpha(a));
    let black = solid(0, 0, 0, 1.0);
    let half_black = solid(0, 0, 0, 0.5);
    let (background, rest) = colors.split_first().unwrap();
    let (shadowed, text) = rest.split_at(rest.len() - 4);
    assert_eq!(*background, solid(255, 0, 0, 0.5));
    // Shadows only fade once, when their color is applied.
    assert_eq!(shadows, 2);
    assert!(shadowed.iter().all(|color| *color == black));
    // The underline, the letters of both parts and the line through the second.
    assert_eq!(
        text,
        [half_black.clone(), black, half_black.clone(), half_black]
    );
}

#[test]
fn lays_out_views_in_text() {
    let mut app = App::start("ViewsInText");
    app.update_until(|tree| tree.views().len() == 2);
    let views = |app: &App, tag: i32| app.tree.nodes[&tag].children.clone();
    let frame = |app: &App, tag: i32| app.tree.nodes[&tag].view.as_ref().unwrap().frame;
    let layout = &app.tree.text(0).layout;
    assert_eq!(layout.text(), "\u{fffc}onetwo\u{fffc}");

    // They're inside the outer text, and placed relative to it. It has padding.
    let text = app.tree.tag(0);
    let [first, second, inside] = views(&app, text)[..] else {
        panic!("expected views in {:?}", app.tree);
    };
    let (box_, button) = (frame(&app, first), frame(&app, second));
    assert_eq!((box_.x, box_.width, box_.height), (5.0, 20.0, 30.0));
    assert_eq!((button.y, button.width, button.height), (5.0, 40.0, 50.0));
    // Both stand on the same line.
    assert_eq!(box_.y + 30.0, button.y + 50.0);
    assert!(button.x > 40.0);
    assert!(frame(&app, text).height >= 60.0);
    // React Native mounts what's inside them next to them.
    let inside = frame(&app, inside);
    assert_eq!((inside.x, inside.y), (button.x + 10.0, button.y + 10.0));
    assert_eq!((inside.width, inside.height), (20.0, 30.0));
    // This one is on a line that isn't shown.
    let cut = views(&app, app.tree.tag(1))[0];
    assert!(app.tree.nodes[&cut].view.as_ref().unwrap().hidden);

    app.run("setSize(35)");
    app.update_until(|tree| tree.nodes[&first].view.as_ref().unwrap().frame.width == 35.0);
    assert_eq!(frame(&app, second).x, button.x + 15.0);

    // Presses go through the text around the view that's pressed.
    app.touch(TouchPhase::Start, second);
    app.touch(TouchPhase::End, second);
    app.log_until("pressed");
}

#[test]
fn describes_lines_to_apps() {
    let lines = r#"lines [["one\n",0,0,20],["two",0,20,20]]"#;
    App::start("TextLayouts").log_until(lines);
}

#[test]
fn aligns_text() {
    let mut app = App::start("TextLayouts");
    app.update_until(is_mounted);
    let frame = |index: usize| app.tree.views()[index].frame;
    let lines = |index: usize| app.tree.text(index).layout.lines();

    // Next to each other, on the same baseline.
    let baseline = |index| f64::from(frame(index).y) + lines(index)[0].ascender;
    assert!(frame(2).y > frame(1).y + 10.0);
    assert!((baseline(1) - baseline(2)).abs() <= 1.0);

    // At the bottom, where it's also pressed and has its views.
    assert_eq!(lines(6)[0].frame.y0, 80.0);
    let text = app.tree.tag(6);
    let view = app.tree.nodes[&text].children[0];
    let view = app.tree.nodes[&view].view.as_ref().unwrap().frame;
    assert!(view.y > 80.0 && view.y + view.height <= 100.0, "{view:?}");

    // On the right.
    assert!((lines(7)[0].frame.x1 - 100.0).abs() < 1.0);

    app.touch_at(TouchPhase::Start, text, 5.0, 90.0);
    app.touch_at(TouchPhase::End, text, 5.0, 90.0);
    app.log_until("pressed");
}

#[test]
fn makes_text_smaller_to_fit() {
    let mut app = App::start("TextLayouts");
    app.update_until(is_mounted);
    let text = &app.tree.text(4).layout;
    assert_eq!(text.text(), "too long to fit");
    assert!(text.width() <= 100.0);
    // As little as possible.
    assert!(text.width() > 90.0, "{}", text.width());
    // This one can't get small enough.
    assert!(app.tree.text(5).layout.text().ends_with('…'));
}

#[test]
fn shows_more_lines_in_the_same_space() {
    let mut app = App::start("TextLayouts");
    app.update_until(is_mounted);
    assert_eq!(app.tree.text(3).layout.text(), "one…");
    app.run("setNumberOfLines(2)");
    app.update_until(|tree| tree.text(3).layout.text() == "one\ntwo");
}

#[test]
fn lays_out_again_when_resized() {
    let mut app = App::start("App");
    app.update_until(is_mounted);

    app.runtime.resize(
        ROOT_TAG,
        WindowMetrics {
            width: 90.0,
            ..WINDOW
        },
    );
    // `useWindowDimensions` renders the last view.
    app.update_until(|tree| tree.views().len() == 5 && tree.views()[0].frame.width == 90.0);
    assert_eq!(app.tree.views()[1].frame.width, 35.0);
    assert_eq!(app.tree.text(2).layout.width(), 70.0);
    assert_eq!(app.tree.text(2).layout.line_count(), 2);
    assert_eq!(app.tree.views()[4].background_color, 0xff00_8000);
}

#[test]
fn lays_out_again_when_resized_while_rendering() {
    let mut app = App::start("ManyViews");
    app.update_until(is_mounted);
    let mut stale = Vec::new();
    // Later each time, as it only matters while React's own layout runs.
    for (attempt, color) in (0..40).zip(["blue", "red"].into_iter().cycle()) {
        let width = 200.0 + attempt as f32;
        app.run(&format!("setColor('{color}')"));
        thread::sleep(Duration::from_micros(250) * attempt);
        app.runtime
            .resize(ROOT_TAG, WindowMetrics { width, ..WINDOW });
        let color = if color == "red" {
            0xffff_0000
        } else {
            0xff00_00ff
        };
        app.update_until(|tree| tree.views()[0].background_color == color);
        if app.tree.views()[0].frame.width != width {
            stale.push(attempt);
        }
    }
    assert!(stale.is_empty(), "kept the old layout: {stale:?}");
}

#[test]
fn has_text_as_large_as_the_user_wants() {
    let window = |font_scale| WindowMetrics {
        font_scale,
        ..WINDOW
    };
    let mut app = App::load_in(window(2.0));
    app.runtime.start_app("TextSizes");
    // JavaScript can say so before or after it's drawn.
    app.log_until("text is 2 times larger");
    if !is_mounted(&app.tree) {
        app.update_until(is_mounted);
    }
    let heights = |tree: &Tree| -> Vec<_> {
        let views = tree.views().into_iter();
        views.map(|view| view.frame.height).collect()
    };
    // The second and last don't follow it, and the third only up to a limit.
    assert_eq!(heights(&app.tree), [40.0, 20.0, 30.0, 40.0, 20.0]);
    let input = |tree: &Tree| tree.nodes[&tree.tag(3)].input.clone().unwrap();
    let style = input(&app.tree).style;
    assert_eq!(style.font_size, 20.0);
    assert_eq!(style.line_height, 40.0);
    assert_eq!(style.letter_spacing, 2.0);

    // It can change while the app runs.
    app.runtime.resize(ROOT_TAG, window(1.0));
    let mut logged = false;
    while !logged || heights(&app.tree) != [20.0; 5] {
        match app.next() {
            Event::TransactionReady => {
                for operation in app.runtime.take_transaction(ROOT_TAG) {
                    app.tree.apply(&operation);
                }
            }
            Event::Log(message) => logged |= message == "text is 1 times larger",
            Event::Error(error) => panic!("{error:?}"),
        }
    }
    let field = input(&app.tree);
    assert_eq!(field.style.font_size, 10.0);
    assert_eq!(field.runs[0].font_size, 10.0);
}

#[test]
fn sends_events_to_components() {
    App::start("App").log_until("laid out 400 wide");
}

#[test]
fn finds_images_next_to_the_bundle() {
    for (scale, name) in [(1.0, "square.png"), (2.0, "square@2x.png")] {
        let mut app = App::load_in(WindowMetrics { scale, ..WINDOW });
        app.runtime.start_app("Picture");
        let image = format!("assets/crates/runtime/tests/app/images/{name}");
        app.log_until(&format!("file:///app/{image} 10x10"));

        let bundled = Path::new(env!("CARGO_TARGET_TMPDIR")).join(image);
        let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/app/images");
        assert_eq!(
            fs::read(bundled).unwrap(),
            fs::read(original.join(name)).unwrap()
        );
    }
}

#[test]
fn picks_the_image_that_fits() {
    let mut app = App::start("Images");
    app.update_until(is_mounted);
    let images: Vec<_> = (0..3)
        .map(|index| app.tree.nodes[&app.tree.tag(index)].image.clone().unwrap())
        .collect();
    let area = Frame {
        x: 3.0,
        y: 3.0,
        width: 94.0,
        height: 94.0,
    };
    let source = |uri: &str| ImageSource {
        uri: uri.to_owned(),
        ..ImageSource::default()
    };
    let image = |uri: &str, scale, resize_mode| Image {
        source: source(uri),
        scale,
        resize_mode,
        area,
        blur: 0.0,
        is_tinted: false,
        tint: 0xff00_0000,
        default_source: ImageSource::default(),
        // React Native's, when there's no source.
        default_scale: 3.0,
    };
    let small = ImageSource {
        method: "POST".to_owned(),
        headers: [("a", "1"), ("b", "2"), ("c", "3")]
            .map(|(name, value)| HttpHeader {
                name: name.to_owned(),
                value: value.to_owned(),
            })
            .into(),
        body: "body".to_owned(),
        cache: CacheMode::ForceCache,
        ..source("file:///small.png")
    };
    assert_eq!(
        images,
        [
            image("file:///large.png", 2.0, ResizeMode::Cover),
            Image {
                source: small,
                ..image("", 1.0, ResizeMode::Contain)
            },
            Image {
                blur: 4.0,
                is_tinted: true,
                tint: 0x7812_3456,
                default_source: source("file:///large.png"),
                default_scale: 2.0,
                ..image("", 1.0, ResizeMode::Cover)
            },
        ]
    );
}

#[test]
fn presses_buttons() {
    let mut app = App::start("Button");
    app.update_until(is_mounted);
    let button = app.tree.tag(0);
    let view = app.tree.views()[0];
    assert_eq!(view.pointer_events, PointerEvents::Auto);
    assert_eq!(
        view.hit_slop,
        Edges {
            left: 1.0,
            top: 2.0,
            right: 3.0,
            bottom: 4.0
        }
    );
    let child = &app.tree.nodes[&app.tree.nodes[&button].children[0]];
    let child = child.view.as_ref().unwrap();
    assert_eq!(child.pointer_events, PointerEvents::None);

    app.touch(TouchPhase::Start, button);
    app.update_until(|tree| tree.views()[0].background_color == 0xffff_0000);
    app.touch(TouchPhase::Move, button);
    app.touch(TouchPhase::End, button);
    assert_eq!(app.log_until("released"), ["pressed at 5", "released"]);
}

#[test]
fn presses_text_inside_text() {
    let mut app = App::start("NestedText");
    app.update_until(|tree| tree.views().len() == 1);
    let tag = app.tree.tag(0);
    let mut press = |x, y, last| {
        app.touch_at(TouchPhase::Start, tag, x, y);
        app.touch_at(TouchPhase::End, tag, x, y);
        app.log_until(last)
    };
    // The lines are from 10 to 70.
    assert_eq!(press(12.0, 20.0, "outer 12"), ["outer 12"]);
    assert_eq!(press(12.0, 40.0, "inner 12"), ["inner 12"]);
    assert_eq!(press(12.0, 60.0, "inner 12"), ["inner 12"]);
    // Next to the text, and in the padding.
    assert_eq!(press(300.0, 40.0, "outer 300"), ["outer 300"]);
    assert_eq!(press(12.0, 5.0, "outer 12"), ["outer 12"]);
}

#[test]
fn tells_what_the_mouse_does() {
    let mut app = App::start("Hovered");
    app.update_until(is_mounted);
    let outer = app.tree.tag(0);
    let [first, second] = app.tree.nodes[&outer].children[..] else {
        panic!("expected two views in {:?}", app.tree);
    };
    let inside = app.tree.nodes[&first].children[0];
    let still = PointerEvent {
        action: PointerAction::Move,
        finger: 0,
        is_primary: true,
        target: inside,
        x: 15.0,
        y: 16.0,
        local_x: 5.0,
        local_y: 6.0,
        button: -1,
        buttons: 0,
        modifiers: Modifiers::default(),
    };
    app.runtime.pointer(still);
    assert_eq!(
        app.log_until("move at 5, button -1 of 0"),
        ["into first", "into inside", "move at 5, button -1 of 0"]
    );
    app.runtime.pointer(PointerEvent {
        target: second,
        ..still
    });
    assert_eq!(
        app.log_until("move at 5, button -1 of 0"),
        [
            "out of inside",
            "out of first",
            "into second",
            "move at 5, button -1 of 0"
        ]
    );

    let right = PointerEvent {
        target: second,
        action: PointerAction::Down,
        button: 2,
        buttons: 2,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
        ..still
    };
    app.runtime.pointer(right);
    app.log_until("down at 5, button 2 of 2 with Ctrl");
    app.runtime.pointer(PointerEvent {
        action: PointerAction::Cancel,
        ..right
    });
    assert_eq!(app.log_until("out of second"), ["cancel", "out of second"]);

    // With the main button, and out of the app.
    app.runtime.pointer(still);
    app.runtime.pointer(PointerEvent {
        action: PointerAction::Click,
        button: 0,
        ..still
    });
    app.log_until("click at 5, button 0 of 0");
    app.runtime.pointer(PointerEvent {
        action: PointerAction::Leave,
        target: ROOT_TAG,
        ..still
    });
    assert_eq!(
        app.log_until("out of first"),
        ["out of inside", "out of first"]
    );
}

#[test]
fn tells_what_fingers_do() {
    let mut app = App::start("Fingers");
    app.update_until(is_mounted);
    let first = app.tree.tag(0);
    let second = app.tree.tag(1);
    let touch = |phase, finger, target, x| {
        app.runtime.touch(Touch {
            phase,
            finger,
            target,
            x,
            y: 0.0,
            local_x: x,
            local_y: 0.0,
        });
    };
    touch(TouchPhase::Start, 1, first, 10.0);
    touch(TouchPhase::Start, 2, second, 20.0);
    touch(TouchPhase::Start, 3, first, 30.0);
    touch(TouchPhase::Move, 3, first, 35.0);
    touch(TouchPhase::End, 1, first, 10.0);
    touch(TouchPhase::Cancel, 2, second, 20.0);
    touch(TouchPhase::End, 3, first, 35.0);
    // Changed, on the same view, and all.
    assert_eq!(
        app.log_until("first end: 3 | |"),
        [
            "first start: 1 | 1 | 1",
            "second start: 2 | 2 | 1 2",
            "first start: 3 | 1 3 | 1 2 3",
            "first move: 1 3 | 1 3 | 1 2 3",
            "first end: 1 | 3 | 2 3",
            "second cancel: 2 | | 3",
            "first end: 3 | |",
        ]
    );
}

#[test]
fn tells_which_keys_are_pressed() {
    let mut app = App::start("Keys");
    app.update_until(is_mounted);
    // The outer one has nothing to draw, so only JavaScript knows it.
    let inside = app.tree.tag(0);
    let down = KeyPress {
        is_down: true,
        key: "k".to_owned(),
        code: "KeyK".to_owned(),
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
        is_repeated: true,
    };
    app.runtime.key(inside, &down);
    assert_eq!(
        app.log_until("outer down k at KeyK with Ctrl again"),
        [
            "capture k at KeyK with Ctrl again",
            "down k at KeyK with Ctrl again",
            "outer down k at KeyK with Ctrl again",
        ]
    );
    app.runtime.key(
        inside,
        &KeyPress {
            is_down: false,
            key: "Meta".to_owned(),
            code: "MetaLeft".to_owned(),
            modifiers: Modifiers::default(),
            is_repeated: false,
        },
    );
    assert_eq!(
        app.log_until("outer up Meta at MetaLeft"),
        ["outer up Meta at MetaLeft"]
    );
}

/// What's typed keeps the styles for measuring, before the app says anything. Those that
/// were deleted come back with the app's own text.
#[test]
fn measures_styled_text_that_is_typed() {
    let mut app = App::start("StyledTyping");
    app.update_until(is_mounted);
    let tag = app.tree.tag(0);
    let height = |tree: &Tree| tree.views()[0].frame.height;
    let input = app.tree.nodes[&tag].input.clone().unwrap();
    let runs = input.runs.iter();
    let runs: Vec<_> = runs.map(|run| (&run.text[..], run.font_size)).collect();
    assert_eq!(runs, [("big", 40.0), (" small", 20.0)]);
    let tall = height(&app.tree);

    for (count, (text, is_tall)) in [("bi small", true), (" small", false), ("big small", true)]
        .into_iter()
        .enumerate()
    {
        let event = TextInputEvent {
            kind: TextInputEventKind::Change,
            key: String::new(),
            text: text.to_owned(),
            selection_start: 0,
            selection_end: 0,
            event_count: count as i32 + 1,
            content_width: 0.0,
            content_height: 0.0,
            scroll: Offset { x: 0.0, y: 0.0 },
        };
        app.runtime.text_input(tag, &event);
        app.update_until(|tree| {
            let input = tree.nodes[&tag].input.as_ref();
            input.is_some_and(|input| input.measured_text == text)
        });
        assert_eq!(height(&app.tree) == tall, is_tall, "{text}");
    }
}

#[test]
fn takes_what_is_typed() {
    let mut app = App::start("Typing");
    app.update_until(is_mounted);
    let input = |tree: &Tree| tree.nodes[&tree.tag(0)].input.clone().unwrap();
    let height = |tree: &Tree| tree.views()[0].frame.height;
    let tag = app.tree.tag(0);
    let first = input(&app.tree);
    assert_eq!(first.runs, []);
    assert_eq!(first.placeholder, "Name");
    assert_eq!(first.style.color, 0xff00_00ff);
    assert_eq!(first.max_length, 20);
    assert_eq!(first.submit_behavior, SubmitBehavior::NewLine);
    assert!(first.multiline && !first.secret);
    assert_eq!((first.area.x, first.area.y), (5.0, 5.0));
    assert!(app.tree.views()[0].focusable);
    assert_eq!(app.tree.views()[0].cursor, Cursor::Text);
    // From `autoFocus`.
    assert!(matches!(
        app.tree.commands[..],
        [MountOperation::Focus { tag: focused }] if focused == tag
    ));
    let one_line = height(&app.tree);
    assert!(one_line > 30.0, "{one_line}");

    let event = |kind, key: &str| TextInputEvent {
        kind,
        key: key.to_owned(),
        text: "a\nb".to_owned(),
        selection_start: 1,
        selection_end: 3,
        event_count: 1,
        content_width: 90.0,
        content_height: 60.0,
        scroll: Offset { x: 0.0, y: 7.0 },
    };
    app.runtime
        .text_input(tag, &event(TextInputEventKind::Change, ""));
    // It grows before the app does anything with it.
    app.update_until(|tree| height(tree) > one_line + 20.0);
    assert_eq!(input(&app.tree).measured_text, "a\nb");
    assert_eq!(input(&app.tree).runs, []);

    for (kind, key, expected) in [
        (TextInputEventKind::Key, "a", "key a"),
        (TextInputEventKind::Key, "", "key Backspace"),
        (TextInputEventKind::Key, "\n", "key Enter"),
        (TextInputEventKind::Select, "", "selected 1 to 3"),
        (TextInputEventKind::Resize, "", "size 90 by 60"),
        (TextInputEventKind::Scroll, "", "scrolled to 7"),
        (TextInputEventKind::Submit, "", "submitted a\nb"),
        (TextInputEventKind::EndEditing, "", "ended with a\nb"),
    ] {
        app.runtime.text_input(tag, &event(kind, key));
        assert_eq!(app.log_until(expected).last().unwrap(), expected);
    }

    app.tree.commands.clear();
    app.run("input.clear(); input.setSelection(2, 4)");
    app.update_until(|tree| tree.commands.len() == 2);
    let edits = app.tree.commands.iter().map(|command| {
        let MountOperation::EditText {
            event_count,
            text,
            selection,
            ..
        } = command
        else {
            panic!("{command:?}");
        };
        (*event_count, text.as_deref(), selection.clone())
    });
    assert_eq!(
        edits.collect::<Vec<_>>(),
        [(1, Some(""), Some(0..0)), (1, None, Some(2..4))]
    );
}

#[test]
fn cancels_presses() {
    let mut app = App::start("Button");
    app.update_until(is_mounted);
    let button = app.tree.tag(0);
    app.touch(TouchPhase::Start, button);
    app.update_until(|tree| tree.views()[0].background_color == 0xffff_0000);
    app.touch(TouchPhase::Cancel, button);
    assert_eq!(app.log_until("released"), ["released"]);
}

#[test]
fn ends_touches_on_deleted_views() {
    let mut app = App::start("Replaced");
    app.update_until(is_mounted);
    let button = app.tree.tag(0);
    app.touch(TouchPhase::Start, button);
    app.update_until(|tree| tree.tag(0) != button);
    app.touch(TouchPhase::End, button);

    // The next touch works only if the previous one has ended.
    let button = app.tree.tag(0);
    app.touch(TouchPhase::Start, button);
    app.touch(TouchPhase::End, button);
    app.log_until("pressed at 5");
}

#[test]
fn scrolls() {
    let mut app = App::start("Scrolling");
    app.log_until("at -15");
    let tag = app.tree.tag(0);
    let scrolling = app.tree.views()[0].scrolling;
    // Between borders of 5.
    assert_eq!(scrolling.range, Offset { x: 0.0, y: 210.0 });
    assert!(scrolling.enabled);
    assert!(scrolling.has_vertical_bar && !scrolling.has_horizontal_bar);
    assert!(scrolling.keeps_bars && scrolling.has_white_bars);
    assert_eq!(scrolling.deceleration_rate, 0.99);
    let snapping = &app.tree.views()[0].snapping;
    assert_eq!(snapping.offsets, [50.0, 120.0]);
    assert!(snapping.one_at_a_time && snapping.is_free_after && !snapping.is_free_before);
    let start = Offset { x: 0.0, y: 20.0 };
    assert!(
        matches!(app.tree.commands[..], [MountOperation::ScrollTo { tag: t, offset, animated: false }]
            if t == tag && offset == start)
    );

    let offset = Offset { x: 0.0, y: 50.0 };
    app.runtime.scrolled(tag, offset);
    let log = app.log_until("at -45");
    assert!(log.contains(&"scrolled 50, 100/305".to_owned()), "{log:?}");

    app.runtime
        .scroll_phase(tag, ScrollPhase::DragStart, offset);
    let velocity = Offset { x: 0.0, y: -2.5 };
    app.runtime.scroll_let_go(tag, offset, velocity, start);
    app.log_until("let go at 50 by -2.5 to 20");
    app.update_until(|tree| tree.commands.len() == 4);
    assert!(matches!(
        app.tree.commands[1..],
        [
            MountOperation::ScrollTo {
                offset: Offset { x: 0.0, y: 30.0 },
                animated: false,
                ..
            },
            MountOperation::ScrollToEnd { animated: true, .. },
            MountOperation::FlashScrollbars { .. }
        ]
    ));

    app.runtime
        .scroll_phase(tag, ScrollPhase::MomentumStart, offset);
    app.log_until("goes on at 50");
    app.runtime
        .scroll_phase(tag, ScrollPhase::MomentumEnd, offset);
    app.log_until("stopped at 50");
}

#[test]
fn reports_errors_from_components() {
    let app = App::start("Broken");
    loop {
        if let Event::Error(error) = app.next() {
            assert!(error.message.contains("broken component"), "{error:?}");
            break;
        }
    }
}

#[test]
fn opens_modals_as_large_as_the_window() {
    let mut app = App::start("Modals");
    let WindowMetrics { width, height, .. } = WINDOW;
    // Right from the start.
    let size = format!("{width}x{height}");
    let mut log = app.log_until("shown");
    if !log.contains(&size) {
        log.extend(app.log_until(&size));
    }
    log.retain(|message| message.ends_with(char::is_numeric));
    assert_eq!(log, [size]);

    app.runtime.resize(
        ROOT_TAG,
        WindowMetrics {
            width: 300.0,
            height: 200.0,
            ..WINDOW
        },
    );
    app.log_until("300x200");
    let modals: Vec<_> = app.tree.modals.drain().collect();
    let [(modal, ModalAnimation::Slide)] = modals[..] else {
        panic!("{modals:?}");
    };
    app.runtime.request_close(modal);
    app.update_until(|tree| !tree.nodes.contains_key(&modal));
}

#[test]
fn ends_layout_animations_where_views_should_be() {
    /// All views, with how deep they are.
    fn describe(tree: &Tree, tag: i32, depth: usize, views: &mut Vec<(usize, ViewData)>) {
        for child in &tree.nodes[&tag].children {
            views.push((depth, tree.nodes[child].view.clone().unwrap()));
            describe(tree, *child, depth + 1, views);
        }
    }
    let [plain, animated] = ["Changes", "AnimatedChanges"].map(|name| {
        let mut app = App::start(name);
        let mut frames = 0;
        loop {
            // One for each frame, also without a change.
            let operations = app.runtime.take_transaction(ROOT_TAG);
            frames += usize::from(!operations.is_empty());
            for operation in &operations {
                app.tree.apply(operation);
            }
            match app.events.recv_timeout(Duration::from_millis(2)) {
                Ok(Event::Log(message)) if message == "settled" => break,
                Ok(Event::Error(error)) => panic!("{error:?}"),
                _ => {}
            }
        }
        let mut views = Vec::new();
        describe(&app.tree, ROOT_TAG, 0, &mut views);
        // Those that were removed are gone too.
        assert_eq!(app.tree.nodes.len(), views.len() + 1);
        assert!(frames > 0);
        (views, frames)
    });
    assert!(animated.1 > 2 * plain.1, "{} {}", animated.1, plain.1);
    assert_eq!(animated.0, plain.0);
}

#[test]
fn calls_the_modules_of_apps() {
    let mut log = App::start("CallsModule").log_until("done");
    log.retain(|message| message != "Running \"CallsModule\"");
    assert_eq!(
        log,
        [
            "birthday,count,fail,panic,reverse,wait,onNumber",
            r#"{"firstName":"Zoé 👋","age":31,"friends":[{"firstName":"","age":null,"friends":[],"notes":{}}],"notes":{"a":0.5,"b":-2}}"#,
            "Error: no 👋",
            "Error: Test.birthday can't use argument 1: missing field `firstName`",
            "Error: Native modules can't take functions, symbols or `BigInt`s",
            "Error: Native modules can't take values with that many levels",
            // Slow ones don't hold up others.
            "fast",
            "slow",
            "Error: Test.wait can't use argument 1: it's null, not u64",
            "Error: Test.panic panicked: oh no",
            "done",
        ]
    );
}

#[test]
fn finds_the_same_modules_again() {
    let mut log = App::start("FindsModulesAgain").log_until("Missing null");
    log.retain(|message| !message.starts_with("Running"));
    assert_eq!(
        log,
        [
            "Appearance true",
            "PlatformConstants true",
            "Test true",
            "Missing null"
        ]
    );
}

#[test]
fn makes_the_components_of_apps() {
    let app = App::start("ShowsComponents");
    let mut log = Vec::new();
    // Those made until one of them is this.
    let mut make = |until: &str| {
        let mut made = Vec::new();
        while !made.iter().any(|name| name == until) {
            match app.next() {
                Event::TransactionReady => {
                    let operations = app.runtime.take_transaction(ROOT_TAG);
                    made.extend(operations.into_iter().filter_map(|operation| {
                        let MountOperation::SetElement { element, .. } = operation else {
                            return None;
                        };
                        let element = Nested::new(0, element, Vec::new());
                        Some(element.get::<String>().cloned().unwrap_or_default())
                    }));
                }
                Event::Log(message) => log.push(message),
                Event::Error(error) => panic!("{error:?}"),
            }
        }
        made.sort();
        made
    };
    // One has no name.
    assert_eq!(
        make("second 1000000"),
        ["", "first ff123456", "second 1000000"]
    );
    // Only what changed. What's gone is missing again.
    app.runtime.set_preferences(Preferences {
        color_scheme: ColorScheme::Dark,
        ..PREFERENCES
    });
    assert_eq!(make("third 0"), ["third 0"]);
    log.retain(|message| !message.starts_with("Running"));
    assert_eq!(
        log,
        ["Label can't use its properties: missing field `name`"]
    );
}

#[test]
fn passes_binary_data() {
    let mut log = App::start("PassesBytes").log_until("done");
    log.retain(|message| !message.starts_with("Running"));
    assert_eq!(
        log,
        [
            "true 3,2,1",
            "true ",
            // Only the part that the array shows.
            "true 0,4,0,3",
            "1,2,3",
            "Error: Test.reverse can't use argument 1: it's null, not byte array",
            "done",
        ]
    );
}

#[test]
fn sends_events_of_modules() {
    App::start("ListensToModule").log_until("[[1,2,3],[1,2,3,1,2]]");
}

#[test]
fn ends_modules() {
    struct Owned(Sender<()>);

    // It could end at any point of sending one.
    for _ in 0..10 {
        let numbers = Emitter::new();
        let (sender, has_ended) = channel();
        let owned = Owned(sender);
        let module = Module::new("Test")
            .event("onNumber", &numbers)
            .function("own", move || Ok(owned.0.send(())?));
        let mut app = App::load_with(WINDOW, module);
        app.runtime.start_app("HearsNumber");
        let sending = thread::spawn(move || {
            let mut number = 0;
            while numbers.emit(number).is_ok() {
                number += 1;
                thread::sleep(Duration::from_micros(50));
            }
        });
        app.log_until("heard");
        assert!(!sending.is_finished());
        drop(app);
        // Before another app could start.
        assert_eq!(has_ended.try_recv(), Err(TryRecvError::Disconnected));
        sending.join().unwrap();
    }
}

#[test]
fn ends_while_a_module_is_busy() {
    let mut app = App::start("KeepsModuleBusy");
    app.log_until("started");
    drop(app);
    // Until it's done, which nobody waits for anymore.
    thread::sleep(Duration::from_millis(400));
}

#[test]
fn reports_unsupported_components() {
    let log = App::start("Unsupported").log_until("shown");
    let reports: Vec<_> = log
        .iter()
        .filter(|m| m.contains("isn't supported"))
        .collect();
    // Once, though it's used twice.
    assert_eq!(
        reports,
        [
            "The native component AndroidProgressBar isn't supported yet, so it's shown as a plain view."
        ]
    );
}

#[test]
fn has_all_of_react_native() {
    let app = App::start("Everything");
    let mut said = Vec::new();
    loop {
        match app.next() {
            Event::TransactionReady => {
                app.runtime.take_transaction(ROOT_TAG);
            }
            Event::Log(message) if message == "used everything" => break,
            Event::Log(message) => said.push(message),
            // The others are logged too.
            Event::Error(error) => assert!(!error.is_fatal, "{error:?}"),
        }
    }
    // React Native says these about itself.
    said.retain(|message| !message.contains("deprecated") && !message.contains("extracted"));
    said.sort();
    let component = |name| {
        format!("The native component {name} isn't supported yet, so it's shown as a plain view.")
    };
    let expected = [
        "<InputAccessoryView> is only supported on iOS.",
        "Running \"Everything\"",
        &component("AndroidDrawerLayout"),
        &component("AndroidProgressBar"),
        "ToastAndroid is not supported on this platform.",
        "copied text é👋",
        "focused: true, state: active",
        // Its Babel preset drops exported enums.
        "missing: VirtualViewMode",
        "pasted é👋",
    ];
    assert_eq!(said, expected);
}

#[test]
fn follows_the_window_and_the_desktop() {
    let mut app = App::start("System");
    app.log_until("initial link: null");

    app.runtime.set_visible(true);
    app.runtime.set_visible(false);
    app.runtime.set_visible(false);
    assert_eq!(app.log_until("background, now background").len(), 1);
    app.runtime.set_visible(true);
    assert_eq!(app.log_until("active, now active").len(), 1);

    app.runtime.set_focused(false);
    app.runtime.set_focused(true);
    assert_eq!(app.log_until("focus"), ["blur", "focus"]);

    set_color_scheme(&app, ColorScheme::Dark);
    set_color_scheme(&app, ColorScheme::Dark);
    assert_eq!(
        app.log_until("looks dark"),
        ["changed to dark", "looks dark"]
    );

    // What the app chooses stays, whatever the system does.
    app.run("Appearance.setColorScheme('light')");
    assert_eq!(
        app.log_until("looks light"),
        ["chose Some(Light)", "changed to light", "looks light"]
    );
    set_color_scheme(&app, ColorScheme::Light);
    set_color_scheme(&app, ColorScheme::Dark);
    app.run("Appearance.setColorScheme('unspecified')");
    assert_eq!(
        app.log_until("looks dark"),
        ["chose None", "changed to dark", "looks dark"]
    );
}

#[test]
fn knows_what_the_user_needs() {
    let mut app = App::start("System");
    app.log_until("initial link: null");
    let is_on = |app: &mut App, question: &str, is_on: bool| {
        app.run(&format!(
            "AccessibilityInfo.{question}().then(isOn => console.log(`it's ${{isOn}}`))"
        ));
        app.log_until(&format!("it's {is_on}"));
    };
    is_on(&mut app, "isReduceMotionEnabled", false);
    let preferences = Preferences {
        reduced_motion: true,
        high_contrast: true,
        ..PREFERENCES
    };
    app.runtime.set_preferences(preferences);
    app.runtime.set_preferences(preferences);
    app.runtime.set_assisted(true);
    assert_eq!(
        app.log_until("screenReader true"),
        [
            "reduceMotion true",
            "darkerSystemColors true",
            "screenReader true"
        ]
    );
    is_on(&mut app, "isReduceMotionEnabled", true);
    is_on(&mut app, "isDarkerSystemColorsEnabled", true);
    is_on(&mut app, "isScreenReaderEnabled", true);
    for unknown in [
        "isBoldTextEnabled",
        "isGrayscaleEnabled",
        "isInvertColorsEnabled",
        "isReduceTransparencyEnabled",
        "isShowBordersEnabled",
        "prefersCrossFadeTransitions",
    ] {
        is_on(&mut app, unknown, false);
    }

    app.run("AccessibilityInfo.announceForAccessibility('Saved')");
    app.log_until("announced Saved");
    let announce = "AccessibilityInfo.announceForAccessibilityWithOptions";
    app.run(&format!("{announce}('Lost', {{priority: 'high'}})"));
    app.log_until("announced Lost at once");
    app.run(&format!(
        "{announce}('Found', {{priority: 'high', queue: true}})"
    ));
    app.log_until("announced Found");
}

#[test]
fn passes_on_links() {
    let mut app = App::start("System");
    app.log_until("initial link: null");
    app.run("report(Linking.openURL('https://example.org/'))");
    assert_eq!(
        app.log_until("resolved"),
        ["asked to open https://example.org/", "resolved"]
    );
    app.run("report(Linking.canOpenURL('mailto:'))");
    assert_eq!(
        app.log_until("resolved"),
        ["asked to check mailto:", "resolved"]
    );
    app.run("report(Linking.openURL('broken:'))");
    app.log_until("rejected: it's broken");
    app.run("report(Linking.openSettings())");
    app.log_until("rejected: Desktops have no settings for each app to open.");
}

fn set_color_scheme(app: &App, color_scheme: ColorScheme) {
    app.runtime.set_preferences(Preferences {
        color_scheme,
        ..PREFERENCES
    });
}

#[test]
fn starts_in_dark_mode() {
    let (sender, events) = channel();
    let runtime = Runtime::new(
        Recorder(sender),
        Arc::default(),
        &[],
        WINDOW,
        Preferences {
            color_scheme: ColorScheme::Dark,
            ..PREFERENCES
        },
        Native::default(),
        None,
    );
    runtime.load_script(BUNDLE.as_slice(), "file:///app/index.js");
    runtime.start_app("System");
    let mut app = App {
        runtime,
        events,
        tree: Tree::new(),
    };
    let log = app.log_until("initial link: null");
    assert!(log.contains(&"looks dark".to_owned()), "{log:?}");
    assert!(!log.contains(&"looks light".to_owned()), "{log:?}");
}

#[test]
fn rejects_apps_compiled_for_another_hermes() {
    let mut script = BUNDLE.clone();
    // The version follows the eight bytes all compiled files start with.
    script[8] += 1;
    let (sender, events) = channel();
    let runtime = Runtime::new(
        Recorder(sender),
        Arc::default(),
        &[],
        WINDOW,
        PREFERENCES,
        Native::default(),
        None,
    );
    runtime.load_script(script, "file:///app/index.js");
    runtime.start_app("App");
    let error = loop {
        if let Event::Error(error) = events.recv_timeout(Duration::from_secs(10)).unwrap() {
            break error;
        }
    };
    assert!(error.is_fatal);
    assert!(
        error.message.contains("Wrong bytecode version"),
        "{error:?}"
    );
}

#[test]
fn stops_before_the_app_is_mounted() {
    drop(App::start("App"));
}
