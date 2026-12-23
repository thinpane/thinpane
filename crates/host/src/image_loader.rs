use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, Weak},
};

use data_url::DataUrl;
use peniko::ImageData;
use url::Url;

use crate::{image::Placing, workers::Workers};

/// Larger files aren't pictures, and would only fill the memory.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// An image to show in a certain way.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Request {
    pub uri: Arc<str>,
    pub placing: Placing,
    /// The standard deviation in physical pixels, as the bits of an `f32`.
    pub blur: u32,
}

/// An image that's being loaded or that was. It's shared by the views that show
/// it, and gone with the last of them.
pub struct Loading {
    pub request: Request,
    result: OnceLock<Result<Picture, String>>,
}

impl Loading {
    /// Nothing until it's done.
    pub fn result(&self) -> Option<Result<&Picture, &str>> {
        Some(self.result.get()?.as_ref().map_err(String::as_str))
    }
}

pub struct Picture {
    /// The file's size in pixels.
    pub size: (u32, u32),
    /// Not larger than it's shown.
    pub pixels: ImageData,
}

/// Loads images on other threads.
pub struct ImageLoader {
    images: HashMap<Request, Weak<Loading>>,
    workers: Arc<Workers>,
    on_loaded: Arc<dyn Fn() + Send + Sync>,
}

impl ImageLoader {
    /// `on_loaded` is called on another thread whenever an image is done.
    pub fn new(workers: Arc<Workers>, on_loaded: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            images: HashMap::new(),
            workers,
            on_loaded: Arc::new(on_loaded),
        }
    }

    pub fn load(&mut self, request: Request) -> Arc<Loading> {
        if let Some(image) = self.images.get(&request).and_then(Weak::upgrade) {
            return image;
        }
        self.images.retain(|_, image| image.strong_count() > 0);
        let image = Arc::new(Loading {
            request: request.clone(),
            result: OnceLock::new(),
        });
        self.images.insert(request, Arc::downgrade(&image));
        let waiting = Arc::downgrade(&image);
        let on_loaded = self.on_loaded.clone();
        self.workers.run(move || {
            // Maybe no view needs it any more.
            if let Some(image) = waiting.upgrade() {
                // Nobody else sets it.
                let _ = image.result.set(load(&image.request));
                on_loaded();
            }
        });
        image
    }
}

/// The size of an image in pixels, once it's the right way up.
pub fn size(uri: &str) -> Result<(u32, u32), String> {
    read(uri)
        .and_then(|file| {
            let image = images::Image::open(&file).map_err(|error| error.to_string())?;
            Ok((image.width(), image.height()))
        })
        .map_err(|reason| failure(uri, &reason))
}

fn load(request: &Request) -> Result<Picture, String> {
    read(&request.uri)
        .and_then(|file| decode(&file, request))
        .map_err(|reason| failure(&request.uri, &reason))
}

fn failure(uri: &str, reason: &str) -> String {
    // Those with the image in them can be very long.
    const LONGEST: usize = 200;
    let shortened: String = uri.chars().take(LONGEST).collect();
    let dots = if shortened.len() < uri.len() {
        "…"
    } else {
        ""
    };
    format!("Failed to load the image {shortened}{dots}: {reason}")
}

fn decode(file: &[u8], request: &Request) -> Result<Picture, String> {
    let image = images::Image::open(file).map_err(|error| error.to_string())?;
    let size = (image.width(), image.height());
    let shown = request.placing.place(size);
    let pixels = image
        .decode(shown.width, shown.height)
        .map_err(|error| error.to_string())?;
    let blur = f32::from_bits(request.blur);
    if blur <= 0.0 {
        return Ok(Picture { size, pixels });
    }
    // It's decoded smaller than it's shown when the file has fewer pixels.
    let grown_x = shown.width as f32 / pixels.width as f32;
    let grown_y = shown.height as f32 / pixels.height as f32;
    let pixels = images::blur(&pixels, blur / (grown_x * grown_y).sqrt());
    Ok(Picture { size, pixels })
}

fn read(uri: &str) -> Result<Vec<u8>, String> {
    if Path::new(uri).is_absolute() {
        return read_file(Path::new(uri));
    }
    let url = Url::parse(uri).map_err(|error| format!("its address is wrong: {error}"))?;
    match url.scheme() {
        "file" => {
            let path: PathBuf = url
                .to_file_path()
                .map_err(|()| "its address isn't a path on this computer")?;
            read_file(&path)
        }
        "data" => {
            let url = DataUrl::process(uri).map_err(|error| format!("{error:?}"))?;
            let (file, _) = url
                .decode_to_vec()
                .map_err(|error| format!("its data isn't Base64: {error:?}"))?;
            Ok(file)
        }
        "http" | "https" => Err("images from the web aren't supported yet".to_owned()),
        scheme => Err(format!("`{scheme}:` addresses aren't supported")),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    // Reading others, like pipes, may never end.
    if !metadata.is_file() {
        return Err("it isn't a file".to_owned());
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err("the file is too large".to_owned());
    }
    fs::read(path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use runtime::ResizeMode;

    use super::*;

    const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../images/tests/files");

    fn request(uri: &str, width: u32) -> Request {
        Request {
            uri: uri.into(),
            placing: Placing::new(ResizeMode::Cover, (width, width / 2), 1.0),
            blur: 0,
        }
    }

    fn loader() -> (ImageLoader, Receiver<()>) {
        let (sender, loaded) = channel();
        let loader = ImageLoader::new(Arc::default(), move || {
            let _ = sender.send(());
        });
        (loader, loaded)
    }

    #[test]
    fn shares_images_until_the_last_is_gone() {
        let (mut loader, loaded) = loader();
        let uri = format!("{FILES}/quarters.png");
        let image = loader.load(request(&uri, 20));
        loaded.recv().unwrap();
        let picture = image.result().unwrap().unwrap();
        assert_eq!(picture.size, (40, 20));
        assert_eq!((picture.pixels.width, picture.pixels.height), (20, 10));

        let same = loader.load(request(&uri, 20));
        assert!(Arc::ptr_eq(&image, &same));
        let larger = loader.load(request(&uri, 40));
        assert!(!Arc::ptr_eq(&image, &larger));

        let gone = Arc::downgrade(&image);
        drop((image, same));
        assert!(gone.upgrade().is_none());
    }

    #[test]
    fn reads_files_and_data() {
        let expected = fs::read(format!("{FILES}/quarters.png")).unwrap();
        for uri in [
            format!("{FILES}/quarters.png"),
            format!("file://{FILES}/quarters.png"),
            format!("file://{FILES}/%71uarters.png"),
        ] {
            assert!(read(&uri).unwrap() == expected, "{uri}");
        }
        assert_eq!(read("data:image/png;base64,aGk=").unwrap(), b"hi");
        assert_eq!(read("data:,h%69").unwrap(), b"hi");
    }

    #[test]
    fn measures_images() {
        assert_eq!(size(&format!("{FILES}/turned.jpg")), Ok((40, 20)));
        let long = format!("data:,{}", "é".repeat(1000));
        let error = size(&long).unwrap_err();
        assert!(error.contains("é…: it isn't"), "{error}");
        assert!(error.chars().count() < 300, "{error}");
    }

    #[test]
    fn says_why_an_image_is_missing() {
        for (uri, reason) in [
            ("https://example.com/a.png", "from the web"),
            ("square.png", "its address is wrong"),
            ("content://a", "`content:`"),
            ("data:image/png;base64,?", "Base64"),
            (FILES, "isn't a file"),
        ] {
            let error = read(uri).unwrap_err();
            assert!(error.contains(reason), "{uri}: {error}");
        }
        assert!(read(&format!("{FILES}/missing.png")).is_err());
    }
}
