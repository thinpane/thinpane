//! Checks how views are drawn.
#![cfg(target_os = "linux")]

mod common;

use common::assert_screenshot;

#[test]
fn stacking() {
    assert_screenshot("Stacking", 400, 200);
}

#[test]
fn borders() {
    assert_screenshot("Borders", 520, 220);
}

#[test]
fn outlines() {
    assert_screenshot("Outlines", 220, 120);
}
