//! Checks how text is drawn.

use crate::assert_screenshot;

#[test]
fn cut_text() {
    assert_screenshot("CutText", 420, 320);
}
