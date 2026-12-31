//! Checks what `@thinpane/clipboard` does.

use thinpane_testing::{App, Board, Role::Button};

use crate::open;

/// Does things one after the other, and checks how they end.
struct Checker {
    app: App,
    count: usize,
}

impl Checker {
    fn open() -> Self {
        Self {
            app: open("Copying", 400, 1200),
            count: 0,
        }
    }

    #[track_caller]
    fn check(&mut self, action: &str, result: &str) {
        self.count += 1;
        self.app.click_on(Button.named(action));
        let line = format!("{}. {action}: {result}", self.count);
        self.app.wait_for_element(line.as_str());
    }
}

#[test]
fn copies() {
    const HTML: &str = "text/html;charset=utf-8";
    let mut checker = Checker::open();
    checker.check("Set", "true");
    assert_eq!(checker.app.wait_for_offer(Board::Clipboard), "é👋");
    checker.check("Has", "true");
    checker.check("Get", r#""é👋""#);
    checker.check("Set and get", r#""now""#);
    assert_eq!(checker.app.wait_for_offer(Board::Clipboard), "now");

    checker.check("Set HTML", "true");
    let copied = checker
        .app
        .wait_for_data(["text/plain;charset=utf-8", HTML])
        .map(|data| String::from_utf8(data).unwrap());
    assert_eq!(copied, ["é a", "<meta charset='utf-8'><p>é <b>a</b></p>"]);
    checker.check("Get", r#""é a""#);
    checker.check("Get HTML", r#""<p>é <b>a</b></p>""#);
}

#[test]
fn pastes_from_other_apps() {
    let mut checker = Checker::open();
    checker.check("Has", "false");
    checker.check("Get", r#""""#);
    checker.check("Get HTML", r#""""#);

    checker.app.offer(Board::Clipboard, "a < é");
    checker.check("Has", "true");
    checker.check("Get", r#""a < é""#);
    checker.check("Get HTML", r#""a &lt; é""#);

    let html = "<meta charset='utf-8'><i>a</i> &lt; é";
    checker.app.offer_data("text/html", html.as_bytes());
    checker.check("Has", "true");
    checker.check("Get", r#""a < é""#);
    checker.check("Get HTML", r#""<i>a</i> &lt; é""#);

    checker.app.offer_data("image/png", b"");
    checker.check("Has", "false");
    checker.check("Get", r#""""#);

    checker.app.offer_nothing(Board::Clipboard);
    checker.check(
        "Get",
        "ERR_PASTE_FAILURE the app that copied doesn't answer",
    );
}

/// The one in the app, which is red and has 2 by 1 pixels.
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 159,
    129, 1, 0, 8, 254, 1, 255, 72, 197, 102, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn copies_images() {
    let mut checker = Checker::open();
    checker.check("Has image", "false");
    checker.check("Get PNG", "null");
    checker.check("Set image", "done");
    assert_eq!(checker.app.wait_for_data(["image/png"]), [PNG]);
    checker.check("Has image", "true");
    checker.check("Has", "false");
    checker.check("Same image", "true");
    checker.check(
        "Bad image",
        "ERR_COPY_FAILURE the image isn't in Base64: Invalid symbol 63, offset 0.",
    );

    checker.app.offer_data("image/png", PNG);
    checker.check("Has image", "true");
    checker.check("Same image", "true");
    checker.check("Get JPEG", r#""data:image/jpeg;base64 2x1""#);

    // The smallest bitmap: a header, and then a pixel in 4 bytes.
    let mut bitmap = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0".to_vec();
    bitmap.extend(b"\x28\0\0\0\x01\0\0\0\x01\0\0\0\x01\0\x18\0");
    bitmap.extend([0; 24]);
    bitmap.extend([0, 0, 255, 0]);
    checker.app.offer_data("image/bmp", &bitmap);
    checker.check("Get PNG", r#""data:image/png;base64 1x1""#);

    checker.app.offer_data("image/svg+xml", b"<svg/>");
    checker.check("Has image", "false");
    checker.check("Get PNG", "null");
}

#[test]
fn copies_files() {
    let mut checker = Checker::open();
    checker.check("Get files", "[]");
    checker.check("Set files", "done");
    let [copied] = checker.app.wait_for_data(["text/uri-list"]);
    assert_eq!(copied, b"file:///a/b%20c.txt\r\nfile:///d/\r\n");
    checker.check("Has files", "true");
    checker.check("Get files", r#"["file:///a/b%20c.txt","file:///d/"]"#);
    checker.check(
        "Bad files",
        "ERR_COPY_FAILURE `https://example.org/` isn't the `file://` address of a file",
    );

    checker.app.offer_data(
        "text/uri-list",
        b"# a comment\r\nfile:///e.png\r\nhttps://example.org/\r\n",
    );
    checker.check("Get files", r#"["file:///e.png"]"#);
    checker
        .app
        .offer_data("text/uri-list", b"https://example.org/\r\n");
    checker.check("Has files", "false");
}
