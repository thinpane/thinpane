//! Checks how text is drawn.

use crate::{assert_screenshot, assert_screenshot_when};

#[test]
fn app_fonts() {
    assert_screenshot("AppFonts", 220, 160);
}

#[test]
fn cut_text() {
    assert_screenshot("CutText", 420, 320);
}

#[test]
fn text_layouts() {
    assert_screenshot("TextLayouts", 420, 320);
}

#[test]
fn text_lines() {
    assert_screenshot("TextLines", 420, 300);
}

#[test]
fn views_in_text() {
    // Until the images are loaded, the backgrounds of the text show.
    let images = [(105, 35), (97, 115), (235, 35)];
    let backgrounds = [[255, 255, 0], [128, 255, 128], [255, 255, 0]];
    assert_screenshot_when("ViewsInText", 420, 160, |picture, scale| {
        let to_pixel = |position: u32| (f64::from(position) * scale) as u32;
        !picture.is_blank()
            && images
                .iter()
                .zip(backgrounds)
                .all(|(&(x, y), color)| picture.pixel(to_pixel(x), to_pixel(y)) != color)
    });
}

#[test]
fn text_styles() {
    assert_screenshot("TextStyles", 420, 320);
}
