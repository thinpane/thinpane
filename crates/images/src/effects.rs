use image::{RgbaImage, imageops};
use peniko::{Blob, ImageData};

/// Blurs a decoded image. The deviation is in its pixels. Its edges stay as opaque
/// as they are.
pub fn blur(image: &ImageData, standard_deviation: f32) -> ImageData {
    // Less changes nothing, and more almost nothing.
    let longest = image.width.max(image.height) as f32;
    let standard_deviation = standard_deviation.clamp(0.01, longest.max(1.0));
    let pixels = RgbaImage::from_raw(image.width, image.height, image.data.data().to_vec())
        .expect("decoded images have four bytes for each pixel");
    // The fast one takes as long for any deviation, but blurs too much with small ones.
    let blurred = if standard_deviation < 8.0 {
        imageops::blur(&pixels, standard_deviation)
    } else {
        imageops::fast_blur(&pixels, standard_deviation)
    };
    with_pixels(image, blurred.into_raw())
}

/// Gives a decoded image a single color, which is `0xAARRGGBB`. Only its opacity
/// stays.
pub fn tint(image: &ImageData, color: u32) -> ImageData {
    let multiply = |a: u8, b: u8| ((u16::from(a) * u16::from(b) + 127) / 255) as u8;
    let [alpha, red, green, blue] = color.to_be_bytes();
    let color = [
        multiply(red, alpha),
        multiply(green, alpha),
        multiply(blue, alpha),
        alpha,
    ];
    let (pixels, _) = image.data.data().as_chunks::<4>();
    let tinted = pixels
        .iter()
        .flat_map(|[_, _, _, alpha]| color.map(|channel| multiply(channel, *alpha)))
        .collect();
    with_pixels(image, tinted)
}

fn with_pixels(image: &ImageData, pixels: Vec<u8>) -> ImageData {
    ImageData {
        data: Blob::from(pixels),
        ..image.clone()
    }
}
