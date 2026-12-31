//! Checks what `@thinpane/clipboard` does.

use test_compositor::{App, Board, Role::Button};

use crate::open;

/// Does things one after the other, and checks how they end.
struct Checker {
    app: App,
    count: usize,
}

impl Checker {
    fn open() -> Self {
        Self {
            app: open("Copying", 400, 700),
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
