use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use data_url::DataUrl;
use peniko::ImageData;
use url::Url;

use crate::image::Placing;

/// Decoding takes a lot of memory, so only this many are decoded at once.
const WORKERS: usize = 2;

/// Larger files aren't pictures, and would only fill the memory.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// An image to show in a certain way.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Request {
    pub uri: Arc<str>,
    pub placing: Placing,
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
    /// Those that no view needs any more by the time it's their turn are skipped.
    queue: Option<Sender<Weak<Loading>>>,
    on_loaded: Arc<dyn Fn() + Send + Sync>,
}

impl ImageLoader {
    /// `on_loaded` is called on another thread whenever an image is done.
    pub fn new(on_loaded: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            images: HashMap::new(),
            queue: None,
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
        let queue = self
            .queue
            .get_or_insert_with(|| start_workers(&self.on_loaded));
        queue
            .send(Arc::downgrade(&image))
            .expect("the workers run as long as there's a queue");
        image
    }
}

fn start_workers(on_loaded: &Arc<dyn Fn() + Send + Sync>) -> Sender<Weak<Loading>> {
    let (queue, waiting) = channel();
    let waiting = Arc::new(Mutex::new(waiting));
    for _ in 0..WORKERS {
        let waiting = waiting.clone();
        let on_loaded = on_loaded.clone();
        thread::Builder::new()
            .name("images".to_owned())
            .spawn(move || work(&waiting, &*on_loaded))
            .expect("failed to start a thread");
    }
    queue
}

fn work(waiting: &Mutex<Receiver<Weak<Loading>>>, on_loaded: &dyn Fn()) {
    loop {
        let next = waiting.lock().unwrap().recv();
        let Ok(image) = next else {
            return;
        };
        if let Some(image) = image.upgrade() {
            let result = read(&image.request.uri)
                .and_then(|file| decode(&file, &image.request.placing))
                .map_err(|reason| format!("Failed to load the image: {reason}"));
            // Nobody else sets it.
            let _ = image.result.set(result);
            on_loaded();
        }
    }
}

fn decode(file: &[u8], placing: &Placing) -> Result<Picture, String> {
    let image = images::Image::open(file).map_err(|error| error.to_string())?;
    let size = (image.width(), image.height());
    let shown = placing.place(size);
    let pixels = image
        .decode(shown.width, shown.height)
        .map_err(|error| error.to_string())?;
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
    use runtime::ResizeMode;

    use super::*;

    const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../images/tests/files");

    fn request(uri: &str, width: u32) -> Request {
        Request {
            uri: uri.into(),
            placing: Placing::new(ResizeMode::Cover, (width, width / 2), 1.0),
        }
    }

    fn loader() -> (ImageLoader, Receiver<()>) {
        let (sender, loaded) = channel();
        let loader = ImageLoader::new(move || {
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
