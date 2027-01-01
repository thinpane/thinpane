//! Checks files that are dropped from other apps.

use std::fs;

use thinpane_testing::App;

use crate::{open, output};

const TEXT: &str = "text/plain;charset=utf-8";
const FILES: &str = "text/uri-list";

struct Checker {
    app: App,
    /// The address of a file.
    note: String,
    count: usize,
}

impl Checker {
    /// Each test has files of its own, in a folder with this name.
    fn open(name: &str) -> Self {
        let folder = output("dropped").join(name);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("a note.txt");
        fs::write(&path, "é").unwrap();
        let path = path.to_str().unwrap().replace(' ', "%20");
        let mut app = open("Dropping", 400, 900);
        app.wait_for_element("Still here");
        Self {
            app,
            note: format!("file://{path}"),
            count: 0,
        }
    }

    /// Drags what a file manager would, for that file.
    fn drag_note(&mut self) {
        let addresses = format!("{}\r\n", self.note);
        self.app
            .start_drag(&[(TEXT, b"/a note.txt"), (FILES, addresses.as_bytes())]);
    }

    /// Checks what the app hears next, in this order.
    #[track_caller]
    fn hears(&mut self, lines: &[&str]) {
        for line in lines {
            self.count += 1;
            let line = format!("{}. {line}", self.count);
            self.app.wait_for_element(line.as_str());
        }
    }

    /// The mouse is in the middle of the pixel.
    #[track_caller]
    fn hears_drop(&mut self, target: &str, x: u32, y: u32) {
        self.hears(&[&format!(
            "{target} got true a note.txt text/plain 2 é true at {x}.5 {y}.5 true"
        )]);
    }
}

#[test]
fn gives_views_dropped_files() {
    let mut checker = Checker::open("views");
    checker.drag_note();
    checker.app.move_mouse(150, 100);
    checker.hears(&["outer entered [Files] 0"]);
    checker.app.wait_until_it_takes_drag(true);
    // Only one view is the target, and what's in it changes nothing.
    checker.app.move_mouse(30, 30);
    checker.hears(&["outer left [Files] 0", "inner entered [Files] 0"]);
    checker.app.move_mouse(100, 70);
    checker.app.move_mouse(200, 140);
    checker.hears(&["inner left [Files] 0"]);
    checker.app.wait_until_it_takes_drag(false);
    checker.app.move_mouse(100, 70);
    checker.hears(&["inner entered [Files] 0"]);
    checker.app.wait_until_it_takes_drag(true);
    checker.app.release();
    checker.hears_drop("inner", 100, 70);
    checker.app.wait_for_drops(1);

    // Fields leave them to what they're in.
    checker.drag_note();
    checker.app.move_mouse(250, 40);
    checker.hears(&["outer entered [Files] 0"]);
    checker.app.wait_until_it_takes_drag(true);
    checker.app.release();
    checker.hears_drop("outer", 250, 40);
}

#[test]
fn drops_files_where_views_are() {
    let mut checker = Checker::open("places");
    // It's scrolled, and a target itself.
    checker.drag_note();
    checker.app.move_mouse(50, 200);
    checker.hears(&["second entered [Files] 0"]);
    checker.app.move_mouse(250, 200);
    checker.hears(&["second left [Files] 0", "list entered [Files] 0"]);
    checker.app.wait_until_it_takes_drag(true);
    checker.app.release();
    checker.hears_drop("list", 250, 200);

    // Nobody gets them if the view goes while the mouse stays.
    checker.drag_note();
    checker.app.move_mouse(50, 260);
    checker.app.wait_until_gone("Still here");
    checker.app.wait_until_it_takes_drag(true);
    checker.app.release();
    checker.app.wait_for_drops(2);

    // A modal is in front of all others, also of those that it's in.
    checker.app.click_on("Open modal");
    checker.app.wait_until_gone("Open modal");
    checker.drag_note();
    checker.app.move_mouse(150, 100);
    checker.app.move_mouse(30, 30);
    checker.hears(&["modal entered [Files] 0"]);
    checker.app.move_mouse(150, 100);
    checker.hears(&["modal left [Files] 0"]);
    checker.app.wait_until_it_takes_drag(false);
}

#[test]
fn only_takes_files_and_folders() {
    let mut checker = Checker::open("others");
    let link = b"https://example.com/a.txt\r\n";
    let drags: [&[(&str, &[u8])]; 2] = [&[(TEXT, b"a")], &[(TEXT, link), (FILES, link)]];
    for data in drags {
        checker.app.start_drag(data);
        checker.app.move_mouse(150, 100);
        checker.app.move_mouse(30, 30);
        checker.app.release();
    }
    // The user takes them out of the window again.
    for _ in 0..2 {
        checker.drag_note();
        checker.app.move_mouse(150, 100);
        checker.hears(&["outer entered [Files] 0"]);
        checker.app.remove_mouse();
        checker.hears(&["outer left [Files] 0"]);
        checker.app.release();
    }

    let folder = checker.note.rsplit_once('/').unwrap().0.to_owned();
    let path = folder.strip_prefix("file://").unwrap();
    let addresses = format!("{folder}\r\n{}\r\n", checker.note);
    checker.app.start_drag(&[(FILES, addresses.as_bytes())]);
    checker.app.move_mouse(150, 100);
    checker.hears(&["outer entered [Files] 0"]);
    checker.app.wait_until_it_takes_drag(true);
    checker.app.release();
    checker.hears(&[&format!(
        "outer got others {folder}/ {path}, true a note.txt text/plain 2 é true at 150.5 100.5 true"
    )]);
}

#[test]
fn drags_files_between_windows() {
    let mut checker = Checker::open("windows");
    checker.app.click_on("Open window");
    checker.app.use_window(1);
    checker.app.wait_for(|picture| picture.width() == 200);
    checker.app.use_window(0);
    checker.drag_note();
    checker.app.move_mouse(150, 100);
    checker.hears(&["outer entered [Files] 0"]);
    checker.app.use_window(1);
    checker.app.move_mouse(50, 60);
    checker.app.use_window(0);
    checker.hears(&["outer left [Files] 0", "window entered [Files] 0"]);
    checker.app.release();
    checker.hears_drop("window", 50, 60);
}
