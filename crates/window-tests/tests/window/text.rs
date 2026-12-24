//! Checks how text is drawn.

use crate::assert_screenshot;

#[test]
fn cut_text() {
    assert_screenshot("CutText", 420, 320);
}

#[test]
fn text_lines() {
    assert_screenshot("TextLines", 420, 300);
}

#[test]
fn text_styles() {
    assert_screenshot("TextStyles", 420, 320);
}
