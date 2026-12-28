//! Checks how views are drawn.

use crate::{assert_screenshot, assert_screenshot_when, open};

#[test]
fn stacking() {
    assert_screenshot("Stacking", 400, 200);
}

#[test]
fn borders() {
    assert_screenshot("Borders", 620, 320);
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
fn old_shadows() {
    // The image is loaded once it's not the window's color.
    assert_screenshot_when("OldShadows", 640, 280, |picture, scale| {
        let to_pixel = |position: f64| (position * scale) as u32;
        picture.pixel(to_pixel(320.0), to_pixel(200.0)) != [255; 3]
    });
}

#[test]
fn gradients() {
    assert_screenshot("Gradients", 740, 320);
}

#[test]
fn blending() {
    assert_screenshot("Blending", 620, 320);
}

#[test]
fn filters() {
    assert_screenshot("Filters", 740, 380);
}

#[test]
fn backdrop_filters() {
    assert_screenshot("BackdropFilters", 420, 240);
}

#[test]
fn lists() {
    assert_screenshot("Lists", 740, 240);
}

#[test]
fn images() {
    // All but the last are loaded once their middle isn't the background any more.
    let middles = (0..17).map(|index| (60 + index % 6 * 100, 60 + index / 6 * 100));
    assert_screenshot_when("Images", 620, 320, |picture, scale| {
        let to_pixel = |position: u32| (f64::from(position) * scale) as u32;
        let is_loaded = |(x, y)| picture.pixel(to_pixel(x), to_pixel(y)) != [0xdd; 3];
        !picture.is_blank() && middles.clone().all(is_loaded)
    });
}

#[test]
fn image_effects() {
    let middles = (0..8).map(|index| (60 + index % 4 * 100, 60 + index / 4 * 100));
    assert_screenshot_when("ImageEffects", 420, 220, |picture, scale| {
        let to_pixel = |position: u32| (f64::from(position) * scale) as u32;
        let pixel = |(x, y)| picture.pixel(to_pixel(x), to_pixel(y));
        // The third is animated.
        !picture.is_blank()
            && middles.clone().all(|middle| pixel(middle) != [0xdd; 3])
            && pixel((260, 60)) == [0, 0, 255]
    });
}

#[test]
fn tells_the_app_about_images() {
    // One square for each thing it expects.
    open("ImageEvents", 250, 50)
        .wait_for(|picture| (0..5).all(|index| picture.pixel(index * 50 + 40, 40) == [0, 255, 0]));
}

#[test]
fn draws_frames_for_animations() {
    open("Waiting", 100, 100).wait_for(|picture| picture.pixel(50, 50) == [0, 255, 0]);
}
