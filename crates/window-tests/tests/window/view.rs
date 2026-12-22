//! Checks how views are drawn.

use crate::assert_screenshot;

#[test]
fn stacking() {
    assert_screenshot("Stacking", 400, 200);
}

#[test]
fn borders() {
    assert_screenshot("Borders", 620, 220);
}

#[test]
fn outlines() {
    assert_screenshot("Outlines", 220, 120);
}

#[test]
fn clipping() {
    assert_screenshot("Clipping", 640, 120);
}

#[test]
fn transforms() {
    assert_screenshot("Transforms", 640, 280);
}

#[test]
fn shadows() {
    assert_screenshot("Shadows", 640, 280);
}

#[test]
fn gradients() {
    assert_screenshot("Gradients", 740, 320);
}

#[test]
fn blending() {
    assert_screenshot("Blending", 620, 320);
}
