use std::{
    fs::File,
    io::{BufReader, BufWriter},
    path::Path,
};

/// What a window shows.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    /// Red, green, blue and alpha, row by row from the top left.
    pixels: Vec<u8>,
}

impl Picture {
    pub(crate) fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), width as usize * height as usize * 4);
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The red, green and blue of a pixel.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        assert!(x < self.width && y < self.height);
        let start = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels[start..start + 3].try_into().unwrap()
    }

    /// Whether it's all the same color, as before an app has drawn anything.
    pub fn is_blank(&self) -> bool {
        let (pixels, _) = self.pixels.as_chunks::<4>();
        pixels.iter().all(|pixel| *pixel == pixels[0])
    }

    /// Whether a row of pixels is all the same color.
    pub fn is_blank_row(&self, y: u32) -> bool {
        (1..self.width).all(|x| self.pixel(x, y) == self.pixel(0, y))
    }

    /// The pixels of the first `count` rows.
    pub fn top_rows(&self, count: u32) -> &[u8] {
        &self.pixels[..count as usize * self.width as usize * 4]
    }

    /// Shows where it isn't the same as another picture: in red, over a faded copy
    /// of this one. `None` if no pixel's red, green or blue is off by more than
    /// `tolerance`.
    pub fn difference(&self, other: &Self, tolerance: u8) -> Option<Self> {
        let mut same = (self.width, self.height) == (other.width, other.height);
        let mut difference = self.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let pixel = self.pixel(x, y);
                let matches = x < other.width
                    && y < other.height
                    && pixel
                        .iter()
                        .zip(other.pixel(x, y))
                        .all(|(a, b)| a.abs_diff(b) <= tolerance);
                same &= matches;
                let shown = if matches {
                    pixel.map(|channel| 192 + channel / 4)
                } else {
                    [255, 0, 0]
                };
                let start = (y as usize * self.width as usize + x as usize) * 4;
                difference.pixels[start..start + 3].copy_from_slice(&shown);
            }
        }
        (!same).then_some(difference)
    }

    /// Opens a PNG made by [`Self::save`].
    pub fn open(path: &Path) -> Self {
        let file = File::open(path).expect("failed to open the picture");
        let mut reader = png::Decoder::new(BufReader::new(file))
            .read_info()
            .expect("failed to read the picture");
        let info = reader.info();
        assert_eq!(
            (info.color_type, info.bit_depth),
            (png::ColorType::Rgba, png::BitDepth::Eight),
            "the picture has another format"
        );
        let (width, height) = (info.width, info.height);
        let mut pixels = vec![0; width as usize * height as usize * 4];
        reader
            .next_frame(&mut pixels)
            .expect("failed to read the picture");
        Self::new(width, height, pixels)
    }

    /// Saves it as a PNG.
    pub fn save(&self, path: &Path) {
        let file = File::create(path).expect("failed to create the picture's file");
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&self.pixels))
            .expect("failed to save the picture");
    }
}
