//! Checks what `onPaste` of `TextInput` gets.

use std::fs;

use thinpane_testing::{
    App, Board, Key,
    Role::{Field, MenuItem},
};

use crate::{open, output};

const RED: [u8; 3] = [255, 0, 0];

/// Red, with 2 by 1 pixels.
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 159,
    129, 1, 0, 8, 254, 1, 255, 72, 197, 102, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const TEXT: &str = "text/plain;charset=utf-8";
const FILES: &str = "text/uri-list";

struct Checker {
    app: App,
    count: usize,
}

impl Checker {
    fn open() -> Self {
        Self {
            app: open("Pasting", 400, 700),
            count: 0,
        }
    }

    fn paste_in(&mut self, field: &str) {
        self.app.click_on(Field.named(field));
        self.app.press_key(&[Key::Ctrl], Key::V);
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
}

#[test]
fn tells_apps_of_pasted_text() {
    let mut checker = Checker::open();
    checker.app.offer(Board::Clipboard, "a");
    // The field that takes files is another way here.
    for field in ["Files", "Text"] {
        checker.paste_in(field);
        checker.hears(&[r#"pasted "a" [text/plain]"#, r#"changed "a""#]);
    }
    checker.paste_in("Plain");
    checker.hears(&[r#"changed "a""#]);

    checker.app.right_click_on(Field.named("Text"));
    checker.app.click_on(MenuItem.named("Paste"));
    checker.hears(&[r#"pasted "a" [text/plain]"#, r#"changed "aa""#]);

    checker.app.offer(Board::Selection, "b");
    checker.app.middle_click(300, 20);
    checker.hears(&[r#"pasted "b" [text/plain]"#, r#"changed "ab""#]);
}

#[test]
fn gives_apps_pasted_images() {
    let mut checker = Checker::open();
    checker.app.offer_data("image/png", PNG);
    checker.paste_in("Files");
    checker.hears(&[
        r#"pasted "" [Files]"#,
        "true image.png image/png nowhere undefined: 72 bytes",
    ]);
    checker
        .app
        .wait_for(|picture| picture.pixel(20, 140) == RED);
    // Without the types it's only told that something was pasted.
    checker.paste_in("Text");
    checker.hears(&[r#"pasted "" []"#]);

    // What spreadsheets copy.
    checker
        .app
        .offer_all(&[("image/png", PNG), (TEXT, b"1\t2")]);
    checker.paste_in("Files");
    checker.hears(&[r#"pasted "1\t2" [text/plain]"#, r#"changed "1\t2""#]);
}

#[test]
fn gives_apps_pasted_files() {
    let folder = output("pasted");
    fs::create_dir_all(&folder).unwrap();
    let address = |name: &str, content: &[u8]| {
        let path = folder.join(name);
        fs::write(&path, content).unwrap();
        format!("file://{}", path.to_str().unwrap().replace(' ', "%20"))
    };
    let note = address("a note.txt", "é".as_bytes());
    let image = address("b.png", PNG);
    let other = address("c.pdf", b"?");

    let mut checker = Checker::open();
    let addresses = format!("{note}\r\n{other}\r\n{image}\r\n");
    checker
        .app
        .offer_all(&[(TEXT, b"/the/paths"), (FILES, addresses.as_bytes())]);
    checker.paste_in("Files");
    checker.hears(&[
        r#"pasted "" [Files]"#,
        "true a note.txt text/plain a note.txt: é",
        "true b.png image/png b.png: 72 bytes",
    ]);
    checker
        .app
        .wait_for(|picture| picture.pixel(20, 140) == RED);
    // Others still get the paths.
    checker.paste_in("Plain");
    checker.hears(&[r#"changed "/the/paths""#]);
    checker
        .app
        .offer_all(&[(TEXT, b"/c.pdf"), (FILES, other.as_bytes())]);
    checker.paste_in("Files");
    checker.hears(&[r#"pasted "/c.pdf" [text/plain]"#, r#"changed "/c.pdf""#]);

    // Only fields that take folders or everything get them.
    let folder = other.rsplit_once('/').unwrap().0;
    let heard = format!(
        "folder pasted {folder}/ {}",
        folder.strip_prefix("file://").unwrap()
    );
    let addresses = format!("{folder}\r\n{note}\r\n");
    checker
        .app
        .offer_all(&[(TEXT, b"/paths"), (FILES, addresses.as_bytes())]);
    checker.paste_in("All");
    checker.hears(&[
        r#"pasted "" [Files]"#,
        &heard,
        "true a note.txt text/plain a note.txt: é",
    ]);
    // The other file isn't one of its types.
    checker.paste_in("Folders");
    checker.hears(&[r#"pasted "" [Files]"#, &heard]);
    checker
        .app
        .offer_all(&[(TEXT, b"/pasted"), (FILES, folder.as_bytes())]);
    checker.paste_in("All");
    checker.hears(&[r#"pasted "" [Files]"#, &heard]);
    checker.paste_in("Text");
    checker.hears(&[r#"pasted "/pasted" [text/plain]"#, r#"changed "/pasted""#]);
}
