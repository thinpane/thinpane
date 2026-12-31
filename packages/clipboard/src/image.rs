//! Converts images to what apps want.

use std::io::Cursor;

use base64::{Engine, prelude::BASE64_STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Rgb, RgbImage,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
    metadata::Orientation,
};
use serde::{Deserialize, Serialize};
use thinpane_native::Error;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Png,
    Jpeg,
}

impl Kind {
    fn format(self) -> ImageFormat {
        match self {
            Self::Png => ImageFormat::Png,
            Self::Jpeg => ImageFormat::Jpeg,
        }
    }
}

#[derive(Serialize)]
pub struct Copied {
    /// A `data:` address.
    data: String,
    size: Size,
}

/// In pixels.
#[derive(Debug, PartialEq, Serialize)]
struct Size {
    width: u32,
    height: u32,
}

/// Makes one of the kind that's wanted of any image file. The quality is between 0 and 1, and only
/// for JPEGs.
pub fn convert(file: &[u8], kind: Kind, quality: f32) -> Result<Copied, Error> {
    let quality = quality.clamp(0.0, 1.0);
    let image = Image::open(file)?;
    let (size, converted);
    if image.format == Some(kind.format()) && quality == 1.0 {
        size = image.size();
        converted = None;
    } else {
        let decoded = image.decode()?;
        size = Size {
            width: decoded.pixels.width(),
            height: decoded.pixels.height(),
        };
        converted = Some(decoded.encode(kind, quality)?);
    }
    let base64 = BASE64_STANDARD.encode(converted.as_deref().unwrap_or(file));
    Ok(Copied {
        data: format!("data:{};base64,{base64}", kind.format().to_mime_type()),
        size,
    })
}

/// Makes a PNG of any image file in Base64.
pub fn to_png(base64: &str) -> Result<Vec<u8>, Error> {
    let file = BASE64_STANDARD
        .decode(base64)
        .map_err(|error| format!("the image isn't in Base64: {error}"))?;
    let image = Image::open(&file)?;
    if image.format != Some(ImageFormat::Png) {
        return image.decode()?.encode(Kind::Png, 1.0);
    }
    drop(image);
    Ok(file)
}

/// A file whose start was read.
struct Image<'a> {
    format: Option<ImageFormat>,
    decoder: Box<dyn ImageDecoder + 'a>,
    orientation: Orientation,
}

struct Decoded {
    pixels: DynamicImage,
    /// What its colors mean, if it says so.
    profile: Option<Vec<u8>>,
}

impl<'a> Image<'a> {
    fn open(file: &'a [u8]) -> Result<Self, Error> {
        let reader = ImageReader::new(Cursor::new(file)).with_guessed_format()?;
        let format = reader.format();
        let mut decoder = reader.into_decoder()?;
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        Ok(Self {
            format,
            decoder: Box::new(decoder),
            orientation,
        })
    }

    /// As it's shown.
    fn size(&self) -> Size {
        let (width, height) = self.decoder.dimensions();
        match self.orientation {
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH => Size {
                width: height,
                height: width,
            },
            _ => Size { width, height },
        }
    }

    fn decode(mut self) -> Result<Decoded, Error> {
        let profile = self.decoder.icc_profile().ok().flatten();
        let mut pixels = DynamicImage::from_decoder(self.decoder)?;
        pixels.apply_orientation(self.orientation);
        Ok(Decoded { pixels, profile })
    }
}

impl Decoded {
    fn encode(self, kind: Kind, quality: f32) -> Result<Vec<u8>, Error> {
        let mut file = Vec::new();
        match kind {
            Kind::Png => {
                let mut encoder = PngEncoder::new(&mut file);
                if let Some(profile) = self.profile {
                    encoder.set_icc_profile(profile)?;
                }
                self.pixels.write_with_encoder(encoder)?;
            }
            Kind::Jpeg => {
                let quality = (quality * 100.0).round().max(1.0) as u8;
                let mut encoder = JpegEncoder::new_with_quality(&mut file, quality);
                if let Some(profile) = self.profile {
                    encoder.set_icc_profile(profile)?;
                }
                on_white(&self.pixels).write_with_encoder(encoder)?;
            }
        }
        Ok(file)
    }
}

/// JPEGs can't be transparent.
fn on_white(image: &DynamicImage) -> RgbImage {
    let image = image.to_rgba8();
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [red, green, blue, alpha] = image.get_pixel(x, y).0;
        let blend = |color: u8| {
            let (color, alpha) = (u32::from(color), u32::from(alpha));
            ((color * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        };
        Rgb([red, green, blue].map(blend))
    })
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn file(format: ImageFormat) -> Vec<u8> {
        let mut image = RgbaImage::from_pixel(8, 16, Rgba([255, 0, 0, 255]));
        for pixel in image.pixels_mut().take(64) {
            *pixel = Rgba([0, 0, 0, 0]);
        }
        let mut file = Cursor::new(Vec::new());
        let image = DynamicImage::from(image);
        let image = match format {
            ImageFormat::Jpeg => image.to_rgb8().into(),
            _ => image,
        };
        image.write_to(&mut file, format).unwrap();
        file.into_inner()
    }

    fn open(copied: &Copied, kind: &str) -> RgbaImage {
        let start = format!("data:image/{kind};base64,");
        let base64 = copied.data.strip_prefix(&start).unwrap();
        let file = BASE64_STANDARD.decode(base64).unwrap();
        image::load_from_memory(&file).unwrap().to_rgba8()
    }

    #[test]
    fn converts() {
        for format in [
            ImageFormat::Bmp,
            ImageFormat::Gif,
            ImageFormat::Jpeg,
            ImageFormat::Png,
            ImageFormat::WebP,
        ] {
            let copied = convert(&file(format), Kind::Png, 1.0).unwrap();
            assert_eq!(
                copied.size,
                Size {
                    width: 8,
                    height: 16
                }
            );
            assert_eq!(open(&copied, "png").dimensions(), (8, 16), "{format:?}");
        }
    }

    #[test]
    fn puts_jpegs_on_white() {
        let copied = convert(&file(ImageFormat::Png), Kind::Jpeg, 0.9).unwrap();
        let image = open(&copied, "jpeg");
        assert!(image.get_pixel(4, 2).0.iter().all(|color| *color > 250));
        assert!(image.get_pixel(4, 14)[1] < 10);
        let small = convert(&file(ImageFormat::Png), Kind::Jpeg, 0.0).unwrap();
        assert!(small.data.len() < copied.data.len());
    }

    #[test]
    fn keeps_files_that_are_right() {
        for (format, kind) in [
            (ImageFormat::Png, Kind::Png),
            (ImageFormat::Jpeg, Kind::Jpeg),
        ] {
            let file = file(format);
            let copied = convert(&file, kind, 1.0).unwrap();
            assert!(copied.data.ends_with(&BASE64_STANDARD.encode(&file)));
        }
    }

    #[test]
    fn makes_pngs() {
        for format in [ImageFormat::Jpeg, ImageFormat::Png] {
            let png = to_png(&BASE64_STANDARD.encode(file(format))).unwrap();
            assert_eq!(image::guess_format(&png).unwrap(), ImageFormat::Png);
        }
        assert!(to_png("data:image/png;base64,").is_err());
        assert!(to_png(&BASE64_STANDARD.encode("text")).is_err());
    }
}
