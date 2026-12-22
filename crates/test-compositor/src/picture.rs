use std::{fs::File, io::BufWriter, path::Path};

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

    /// The pixels of the first `count` rows.
    pub fn top_rows(&self, count: u32) -> &[u8] {
        &self.pixels[..count as usize * self.width as usize * 4]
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
