//! Checks how views are drawn.
#![cfg(target_os = "linux")]

mod common;

use common::{BLUE, RED, WHITE, screenshot};

#[test]
fn stacks_views_by_z_index() {
    let picture = screenshot("Stacking", 400, 200);
    // Each box alone, then where they overlap.
    for pair in [0, 200] {
        assert_eq!(picture.pixel(pair + 10, 10), WHITE);
        assert_eq!(picture.pixel(pair + 40, 40), RED);
        assert_eq!(picture.pixel(pair + 140, 140), BLUE);
    }
    assert_eq!(picture.pixel(90, 90), BLUE);
    assert_eq!(picture.pixel(200 + 90, 90), RED);
}
