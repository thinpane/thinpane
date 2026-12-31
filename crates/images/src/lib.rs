//! Decodes images into the pixels to draw. They can come from anyone, so the
//! decoders are written in Rust, and what they can use and break is limited.

mod color;
mod effects;

use std::{
    any::Any,
    fmt,
    io::Cursor,
    panic::{AssertUnwindSafe, catch_unwind},
};

use fast_image_resize::{
    FilterType, PixelTrait, ResizeAlg, ResizeOptions, Resizer,
    images::{TypedImage, TypedImageRef},
    pixels::{U8, U8x3, U8x4},
};
use image::{
    DynamicImage, ImageBuffer, ImageDecoder, ImageError, ImageReader, Limits, Pixel, RgbaImage,
    metadata::Orientation,
};
use peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

pub use effects::{blur, tint};

/// The most memory a decoded image can take, which is 64 megapixels. A small file
/// can claim to be of any size.
const MAX_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// It's in a format we don't decode, or isn't an image.
    Unsupported,
    TooLarge,
    Broken(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unsupported => {
                f.write_str("it isn't a PNG, JPEG, WebP, GIF, BMP or ICO we can decode")
            }
            Self::TooLarge => f.write_str("it has too many pixels"),
            Self::Broken(reason) => write!(f, "it's broken: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ImageError> for Error {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::Unsupported(_) => Self::Unsupported,
            ImageError::Limits(_) => Self::TooLarge,
            error => Self::Broken(error.to_string()),
        }
    }
}

/// The MIME type and the usual extension of a file, if it looks like an image.
pub fn kind(file: &[u8]) -> Option<(&'static str, &'static str)> {
    let format = image::guess_format(file).ok()?;
    Some((format.to_mime_type(), format.extensions_str().first()?))
}

/// An image whose size is known, but whose pixels aren't decoded yet.
pub struct Image<'a> {
    decoder: Box<dyn ImageDecoder + 'a>,
    orientation: Orientation,
    width: u32,
    height: u32,
}

impl<'a> Image<'a> {
    pub fn open(file: &'a [u8]) -> Result<Self, Error> {
        contain_panics(|| {
            let mut limits = Limits::default();
            limits.max_alloc = Some(MAX_BYTES);
            let mut reader = ImageReader::new(Cursor::new(file));
            reader.limits(limits);
            let reader = reader
                .with_guessed_format()
                .map_err(|error| Error::Broken(error.to_string()))?;
            let mut decoder = reader.into_decoder()?;

            let (width, height) = decoder.dimensions();
            let drawn_bytes = u64::from(width) * u64::from(height) * 4;
            if decoder.total_bytes().max(drawn_bytes) > MAX_BYTES {
                return Err(Error::TooLarge);
            }
            // Without a readable one, it's shown the way it's stored.
            let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
            let (width, height) = turn(orientation, width, height);
            Ok(Self {
                decoder: Box::new(decoder),
                orientation,
                width,
                height,
            })
        })
    }

    /// In pixels, the right way up.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// In pixels, the right way up.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Decodes the image and shrinks it to a size in pixels. It never grows. Only
    /// the first frame of an animation is decoded.
    pub fn decode(self, width: u32, height: u32) -> Result<ImageData, Error> {
        contain_panics(|| {
            let mut decoder = self.decoder;
            // Without a readable one, the colors are sRGB.
            let profile = decoder.icc_profile().ok().flatten();
            let mut image = DynamicImage::from_decoder(decoder)?;

            let width = width.clamp(1, self.width);
            let height = height.clamp(1, self.height);
            // It shrinks before the rest, so that there's less to do.
            let (width, height) = turn(self.orientation, width, height);
            if (width, height) != (image.width(), image.height()) {
                image = shrink(image, width, height)?;
            }
            image.apply_orientation(self.orientation);
            let mut image = image.into_rgba8();
            if let Some(profile) = profile {
                color::convert_to_srgb(&mut image, &profile);
            }
            premultiply(&mut image);
            Ok(ImageData {
                width: image.width(),
                height: image.height(),
                data: Blob::from(image.into_raw()),
                format: ImageFormat::Rgba8,
                alpha_type: ImageAlphaType::AlphaPremultiplied,
            })
        })
    }
}

/// The size once turned the right way up, or back.
fn turn(orientation: Orientation, width: u32, height: u32) -> (u32, u32) {
    match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (height, width),
        Orientation::NoTransforms
        | Orientation::Rotate180
        | Orientation::FlipHorizontal
        | Orientation::FlipVertical => (width, height),
    }
}

fn shrink(image: DynamicImage, width: u32, height: u32) -> Result<DynamicImage, Error> {
    // Resizing every pixel format takes megabytes of code, and others are rare.
    let shrunk = match image {
        DynamicImage::ImageLuma8(image) => shrink_pixels::<U8, _>(&image, width, height)?.into(),
        DynamicImage::ImageRgb8(image) => shrink_pixels::<U8x3, _>(&image, width, height)?.into(),
        image => shrink_pixels::<U8x4, _>(&image.into_rgba8(), width, height)?.into(),
    };
    Ok(shrunk)
}

fn shrink_pixels<P: PixelTrait, C: Pixel<Subpixel = u8>>(
    image: &ImageBuffer<C, Vec<u8>>,
    width: u32,
    height: u32,
) -> Result<ImageBuffer<C, Vec<u8>>, Error> {
    let mut shrunk = ImageBuffer::new(width, height);
    let source = TypedImageRef::<P>::from_buffer(image.width(), image.height(), image)
        .expect("both formats have the same size");
    let mut target = TypedImage::<P>::from_buffer(width, height, &mut shrunk)
        .expect("both formats have the same size");
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom));
    Resizer::new()
        .resize_typed(&source, &mut target, &options)
        .map_err(|error| Error::Broken(error.to_string()))?;
    Ok(shrunk)
}

fn premultiply(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = &mut pixel.0;
        if *alpha < 255 {
            for color in [red, green, blue] {
                *color = ((u16::from(*color) * u16::from(*alpha) + 127) / 255) as u8;
            }
        }
    }
}

/// A bug in a decoder only fails the image that hits it.
fn contain_panics<T>(run: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    // Nothing that `run` uses is used after it panics.
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|panic| Err(Error::Broken(message(&*panic))))
}

fn message(panic: &(dyn Any + Send)) -> String {
    let message = panic.downcast_ref::<String>().map(String::as_str);
    message
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("the decoder panicked")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_panics_into_errors() {
        let result = contain_panics::<()>(|| panic!("a bug"));
        assert_eq!(result, Err(Error::Broken("a bug".to_owned())));
    }
}
