//! Decodes the files in `files`. Most show a quarter each of red, green, blue and
//! white, on 40x20 pixels.

use std::{fs, io::Cursor, path::Path};

use image::{
    ColorType, DynamicImage, GrayImage, ImageBuffer, ImageEncoder, Luma, Rgb,
    codecs::png::PngEncoder,
};
use moxcms::ColorProfile;
use peniko::{ImageAlphaType, ImageData, ImageFormat};
use thinpane_images::{Error, Image, blur, tint};

const QUARTERS: [[u8; 4]; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 255, 255],
];

fn read(name: &str) -> Vec<u8> {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    fs::read(files.join(name)).unwrap()
}

fn decode(file: &[u8], width: u32, height: u32) -> ImageData {
    let image = Image::open(file).unwrap().decode(width, height).unwrap();
    assert_eq!(image.format, ImageFormat::Rgba8);
    assert_eq!(image.alpha_type, ImageAlphaType::AlphaPremultiplied);
    assert_eq!(
        image.data.data().len(),
        (image.width * image.height * 4) as usize
    );
    image
}

/// Checks the color in the middle of each quarter. JPEG and WebP change them a
/// little.
#[track_caller]
fn assert_quarters(image: &ImageData, expected: [[u8; 4]; 4]) {
    let (width, height) = (image.width as usize, image.height as usize);
    let quarters = [(1, 1), (3, 1), (1, 3), (3, 3)].map(|(x, y)| {
        let start = (y * height / 4 * width + x * width / 4) * 4;
        <[u8; 4]>::try_from(&image.data.data()[start..start + 4]).unwrap()
    });
    let is_close = quarters
        .as_flattened()
        .iter()
        .zip(expected.as_flattened())
        .all(|(actual, expected)| actual.abs_diff(*expected) <= 6);
    assert!(is_close, "{quarters:?} instead of {expected:?}");
}

fn error(file: &[u8]) -> Error {
    match Image::open(file) {
        Ok(image) => image.decode(40, 20).unwrap_err(),
        Err(error) => error,
    }
}

#[test]
fn decodes_every_format() {
    // The GIF is animated, and its second frame is black.
    for name in [
        "quarters.png",
        "quarters.jpg",
        "quarters.webp",
        "quarters.gif",
        "quarters.bmp",
        "quarters.ico",
    ] {
        let file = read(name);
        let image = Image::open(&file).unwrap();
        assert_eq!((image.width(), image.height()), (40, 20), "{name}");
        assert_quarters(&decode(&file, 40, 20), QUARTERS);
    }
}

#[test]
fn shrinks_but_never_grows() {
    let file = read("quarters.png");
    for (asked, decoded) in [
        ((20, 10), (20, 10)),
        ((8, 20), (8, 20)),
        ((400, 200), (40, 20)),
    ] {
        let image = decode(&file, asked.0, asked.1);
        assert_eq!((image.width, image.height), decoded);
        assert_quarters(&image, QUARTERS);
    }
    let image = decode(&file, 0, 0);
    assert_eq!((image.width, image.height), (1, 1));
}

#[test]
fn shrinks_grays_and_deep_colors() {
    let gray = GrayImage::from_pixel(8, 8, Luma([100]));
    let deep = ImageBuffer::from_pixel(8, 8, Rgb([100_u16 * 257, 50 * 257, 200 * 257]));
    for (image, color) in [
        (DynamicImage::from(gray), [100, 100, 100, 255]),
        (DynamicImage::from(deep), [100, 50, 200, 255]),
    ] {
        let mut file = Cursor::new(Vec::new());
        image.write_to(&mut file, image::ImageFormat::Png).unwrap();
        assert_quarters(&decode(file.get_ref(), 4, 4), [color; 4]);
    }
}

#[test]
fn turns_photos_the_right_way_up() {
    // It's stored on its side.
    let file = read("turned.jpg");
    let image = Image::open(&file).unwrap();
    assert_eq!((image.width(), image.height()), (40, 20));
    for size in [(40, 20), (20, 10)] {
        let image = decode(&file, size.0, size.1);
        assert_eq!((image.width, image.height), size);
        assert_quarters(&image, QUARTERS);
    }
}

#[test]
fn multiplies_colors_by_their_opacity() {
    let expected = [
        [255, 0, 0, 255],
        [0, 128, 0, 128],
        [0, 0, 0, 0],
        [255, 255, 255, 255],
    ];
    let file = read("transparent.png");
    assert_quarters(&decode(&file, 40, 20), expected);
    assert_quarters(&decode(&file, 20, 10), expected);
}

#[test]
fn tints_images() {
    let image = decode(&read("transparent.png"), 40, 20);
    let opaque = [
        [10, 20, 30, 255],
        [5, 10, 15, 128],
        [0; 4],
        [10, 20, 30, 255],
    ];
    assert_quarters(&tint(&image, 0xff0a_141e), opaque);
    let half = [
        [100, 0, 50, 128],
        [50, 0, 25, 64],
        [0; 4],
        [100, 0, 50, 128],
    ];
    assert_quarters(&tint(&image, 0x80c8_0064), half);
}

#[test]
fn blurs_images() {
    let image = decode(&read("quarters.png"), 40, 20);
    assert_quarters(&blur(&image, 1.0), QUARTERS);
    // The edges don't fade.
    let blurred = blur(&image, 4.0);
    assert!(
        blurred
            .data
            .data()
            .as_chunks()
            .0
            .iter()
            .all(|[_, _, _, alpha]| *alpha == 255)
    );
    // The colors of the quarters mix where they meet.
    let middle = (10 * 40 + 20) * 4;
    let [red, green, blue, _] = blurred.data.data()[middle..][..4] else {
        unreachable!()
    };
    for color in [red, green, blue] {
        assert!((100..=155).contains(&color), "{red} {green} {blue}");
    }
    // A small deviation changes nothing you can see.
    let slightly = blur(&image, 0.2);
    assert!(
        slightly
            .data
            .data()
            .iter()
            .zip(image.data.data())
            .all(|(blurred, sharp)| blurred.abs_diff(*sharp) <= 1)
    );
    for deviation in [f32::MIN_POSITIVE / 2.0, f32::INFINITY] {
        assert_eq!(blur(&image, deviation).data.data().len(), 40 * 20 * 4);
    }
}

fn with_profile(color: [u8; 3], profile: Vec<u8>) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = PngEncoder::new(&mut file);
    encoder.set_icc_profile(profile).unwrap();
    encoder
        .write_image(&color.repeat(16), 4, 4, ColorType::Rgb8.into())
        .unwrap();
    file
}

#[test]
fn converts_colors_to_srgb() {
    // This green is less intense in Display P3 than the same numbers in sRGB, and
    // `color(display-p3 0.5 0.7 0.5)` in CSS.
    let profile = ColorProfile::new_display_p3().encode().unwrap();
    let file = with_profile([128, 179, 128], profile);
    assert_quarters(&decode(&file, 4, 4), [[112, 181, 123, 255]; 4]);
}

#[test]
fn ignores_broken_profiles() {
    let file = with_profile([128, 179, 128], b"not a profile".to_vec());
    assert_quarters(&decode(&file, 4, 4), [[128, 179, 128, 255]; 4]);
}

#[test]
fn rejects_other_files() {
    assert_eq!(error(b""), Error::Unsupported);
    assert_eq!(error(b"<svg></svg>"), Error::Unsupported);
    assert_eq!(error(b"II*\0 not enabled"), Error::Unsupported);
}

#[test]
fn rejects_huge_images() {
    // 50000x50000 pixels in 69 bytes.
    assert_eq!(error(&read("huge.png")), Error::TooLarge);
}

#[test]
fn survives_broken_files() {
    for name in [
        "quarters.png",
        "quarters.jpg",
        "quarters.webp",
        "quarters.gif",
        "quarters.bmp",
        "quarters.ico",
    ] {
        let file = read(name);
        let header = &file[..file.len().min(20)];
        assert!(matches!(error(header), Error::Broken(_)), "{name}");
        // Whatever is cut off or changed, it's either decoded or an error.
        for index in 0..file.len() {
            let mut changed = file.clone();
            changed[index] ^= 0xff;
            for file in [&file[..index], &changed] {
                if let Ok(image) = Image::open(file) {
                    let _ = image.decode(40, 20);
                }
            }
        }
    }
}
