use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
};

use bytes::Bytes;
use cache::Cache;
use data_url::DataUrl;
use network::Client;
use peniko::ImageData;
use runtime::{Blobs, CachedImage, ImageSource};
use url::Url;

use crate::{
    downloads::{Download, Downloads, Progress},
    image::Placing,
    visibility::{FrameCount, Visibility, most_needed},
    workers::Workers,
};

/// Larger files aren't pictures, and would only fill the memory.
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// Decoding takes a lot of memory, so only this many images are read at once.
const DECODERS: usize = 2;

/// An image to show in a certain way.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Request {
    pub source: Arc<ImageSource>,
    pub placing: Placing,
    /// The standard deviation in physical pixels, as the bits of an `f32`.
    pub blur: u32,
}

/// An image that's being loaded or that was. It's shared by the views that show
/// it, and gone with the last of them.
pub struct Loading {
    pub request: Request,
    /// If it's from the web or a blob. It's needed again when the view grows.
    download: Option<Arc<Download>>,
    visibility: Arc<Visibility>,
    result: OnceLock<Result<Picture, Failure>>,
}

impl Loading {
    /// Nothing until it's done.
    pub fn result(&self) -> Option<Result<&Picture, &Failure>> {
        Some(self.result.get()?.as_ref())
    }

    pub fn progress(&self) -> Option<Progress> {
        self.download.as_ref()?.progress()
    }

    /// Has to be called in each frame that would show it, so that it comes before others.
    pub fn see(&self) {
        self.visibility.see();
    }

    fn has_failed(&self) -> bool {
        self.result().is_some_and(|result| result.is_err())
    }
}

/// Why there's no image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub reason: String,
    /// What the server answered with, or zero if that isn't why.
    pub status: u16,
}

impl<T: Into<String>> From<T> for Failure {
    fn from(reason: T) -> Self {
        Self {
            reason: reason.into(),
            status: 0,
        }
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
    downloads: Downloads,
    decoding: Arc<Decoding>,
    frames: FrameCount,
    on_change: Arc<dyn Fn(Change) + Send + Sync>,
}

type Job = Box<dyn FnOnce() + Send>;

/// What's done with files once they're there, those of visible images first.
struct Decoding {
    workers: Workers,
    waiting: Mutex<Vec<(Arc<Visibility>, Job)>>,
}

impl Decoding {
    fn run(self: &Arc<Self>, visibility: Arc<Visibility>, job: impl FnOnce() + Send + 'static) {
        self.waiting
            .lock()
            .unwrap()
            .push((visibility, Box::new(job)));
        let decoding = Arc::downgrade(self);
        self.workers.run(move || {
            // Nobody waits for them once the loader is gone.
            if let Some(decoding) = decoding.upgrade() {
                let job = decoding.next();
                drop(decoding);
                job();
            }
        });
    }

    fn next(&self) -> Job {
        let mut waiting = self.waiting.lock().unwrap();
        let needs = waiting.iter().map(|(visibility, _)| visibility.need());
        let place = most_needed(needs).expect("there's a job for each time this is called");
        waiting.remove(place).1
    }
}

/// What happened to an image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// More of it was downloaded.
    Progress,
    Done,
}

impl ImageLoader {
    /// `on_change` is called on another thread.
    pub fn new(
        client: Arc<Client>,
        blobs: Blobs,
        cache: Option<Cache>,
        on_change: impl Fn(Change) + Send + Sync + 'static,
    ) -> Self {
        let on_change = Arc::new(on_change);
        let on_progress = on_change.clone();
        let frames = FrameCount::default();
        let on_progress = move || on_progress(Change::Progress);
        Self {
            images: HashMap::new(),
            downloads: Downloads::new(client, blobs, cache, frames.clone(), on_progress),
            decoding: Arc::new(Decoding {
                workers: Workers::new("images", DECODERS),
                waiting: Mutex::default(),
            }),
            frames,
            on_change,
        }
    }

    /// Has to be called before each frame.
    pub fn start_frame(&self) {
        self.frames.advance();
    }

    pub fn load(&mut self, request: Request) -> Arc<Loading> {
        let shared = self.images.get(&request).and_then(Weak::upgrade);
        // One that failed can work the next time.
        if let Some(image) = shared.filter(|image| !image.has_failed()) {
            return image;
        }
        self.images.retain(|_, image| image.strong_count() > 0);
        let download = self.downloads.get(&request.source);
        let image = Arc::new(Loading {
            request: request.clone(),
            visibility: self.visibility(download.as_ref()),
            download,
            result: OnceLock::new(),
        });
        self.images.insert(request, Arc::downgrade(&image));
        let waiting = Arc::downgrade(&image);
        let on_change = self.on_change.clone();
        let visibility = image.visibility.clone();
        self.run_with_file(image.download.as_ref(), visibility, move |file| {
            // Maybe no view needs it any more.
            if let Some(image) = waiting.upgrade() {
                // Nobody else sets it.
                let _ = image.result.set(load(&image.request, file));
                // From here on only the views keep it.
                drop(image);
                on_change(Change::Done);
            }
        });
        image
    }

    /// Finds the size of an image in pixels, once it's the right way up.
    /// `on_size` is called on another thread.
    pub fn measure(
        &mut self,
        source: ImageSource,
        on_size: impl FnOnce(Result<(u32, u32), String>) + Send + 'static,
    ) {
        let source = Arc::new(source);
        let download = self.downloads.get(&source);
        // The job keeps the download going.
        let kept = download.clone();
        let visibility = self.visibility(download.as_ref());
        self.run_with_file(download.as_ref(), visibility, move |file| {
            drop(kept);
            let size = with_file(&source.uri, file, |file| {
                let image = images::Image::open(file).map_err(|error| error.to_string())?;
                Ok((image.width(), image.height()))
            });
            on_size(size.map_err(|failure| failure.reason));
        });
    }

    /// Downloads an image to the disk, so that it's there when it's shown. `on_done`
    /// is called on another thread, and told whether it's kept: not all servers
    /// allow that. Those that aren't from the web are there anyway.
    pub fn prefetch(
        &mut self,
        source: ImageSource,
        on_done: impl FnOnce(Result<bool, String>) + Send + 'static,
    ) {
        let source = Arc::new(source);
        let download = self.downloads.get(&source);
        if let Some(download) = download.filter(|_| !source.uri.starts_with("blob:")) {
            download.then_on_disk(move |is_kept| {
                on_done(is_kept.map_err(|failure| describe(&source.uri, &failure.reason)));
            });
        } else {
            self.measure((*source).clone(), move |size| on_done(size.map(|_| true)));
        }
    }

    /// Finds out which addresses are in memory, because a view shows them, or on
    /// disk. The others are left out. `on_done` is called on another thread.
    pub fn query(
        &self,
        uris: Vec<String>,
        on_done: impl FnOnce(Vec<CachedImage>) + Send + 'static,
    ) {
        let asked: HashSet<_> = uris.iter().collect();
        let in_memory: HashSet<_> = self
            .images
            .values()
            .filter_map(Weak::upgrade)
            .filter(|image| matches!(image.result(), Some(Ok(_))))
            // With headers it can be another image.
            .filter(|image| image.request.source.headers.is_empty())
            .filter(|image| asked.contains(&image.request.source.uri))
            .map(|image| image.request.source.uri.clone())
            .collect();
        self.downloads.find_on_disk(uris, move |uris| {
            let images = uris.into_iter().map(|(uri, is_on_disk)| CachedImage {
                is_in_memory: in_memory.contains(&uri),
                is_on_disk,
                uri,
            });
            on_done(
                images
                    .filter(|image| image.is_in_memory || image.is_on_disk)
                    .collect(),
            );
        });
    }

    /// Those that need the same download are as visible as each other.
    fn visibility(&self, download: Option<&Arc<Download>>) -> Arc<Visibility> {
        download.map_or_else(
            || Arc::new(Visibility::new(&self.frames)),
            |download| download.visibility.clone(),
        )
    }

    /// Runs a job on a worker, with the file if it's downloaded. They don't wait for
    /// that.
    fn run_with_file(
        &self,
        download: Option<&Arc<Download>>,
        visibility: Arc<Visibility>,
        job: impl FnOnce(Option<Result<Bytes, Failure>>) + Send + 'static,
    ) {
        let Some(download) = download else {
            return self.decoding.run(visibility, move || job(None));
        };
        let decoding = self.decoding.clone();
        download.then(move |file| decoding.run(visibility, move || job(Some(file))));
    }
}

fn load(request: &Request, file: Option<Result<Bytes, Failure>>) -> Result<Picture, Failure> {
    with_file(&request.source.uri, file, |file| decode(file, request))
}

/// Uses a file that was downloaded, or reads it.
fn with_file<T>(
    uri: &str,
    file: Option<Result<Bytes, Failure>>,
    run: impl FnOnce(&[u8]) -> Result<T, String>,
) -> Result<T, Failure> {
    let result = match file {
        Some(Ok(file)) => run(&file).map_err(Failure::from),
        Some(Err(failure)) => Err(failure),
        None => read(uri).and_then(|file| run(&file)).map_err(Failure::from),
    };
    result.map_err(|failure| Failure {
        reason: describe(uri, &failure.reason),
        ..failure
    })
}

fn describe(uri: &str, reason: &str) -> String {
    // Those with the image in them can be very long.
    const LONGEST: usize = 200;
    // Those from the web can have secrets here, and this ends up in logs.
    let uri = match uri.split_once('?') {
        Some((start, _)) if uri.starts_with("http") => start,
        _ => uri,
    };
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
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::mpsc::{Receiver, channel},
        thread,
    };

    use runtime::ResizeMode;

    use super::*;

    const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../images/tests/files");

    fn source(uri: &str) -> ImageSource {
        ImageSource {
            uri: uri.to_owned(),
            ..ImageSource::default()
        }
    }

    fn request(uri: &str, width: u32) -> Request {
        Request {
            source: Arc::new(source(uri)),
            placing: Placing::new(ResizeMode::Cover, (width, width / 2), 1.0),
            blur: 0,
        }
    }

    fn loader() -> (ImageLoader, Receiver<()>) {
        let (sender, loaded) = channel();
        let loader = ImageLoader::new(Arc::default(), Blobs::default(), None, move |change| {
            if change == Change::Done {
                let _ = sender.send(());
            }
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
        let (mut loader, _) = loader();
        let mut size = |uri: &str| {
            let (sender, size) = channel();
            loader.measure(source(uri), move |size| sender.send(size).unwrap());
            size.recv().unwrap()
        };
        assert_eq!(size(&format!("{FILES}/turned.jpg")), Ok((40, 20)));
        let long = format!("data:,{}", "é".repeat(1000));
        let error = size(&long).unwrap_err();
        assert!(error.contains("é…: it isn't"), "{error}");
        assert!(error.chars().count() < 300, "{error}");
    }

    #[test]
    fn prefetches_and_finds_images() {
        let (mut loader, loaded) = loader();
        let uri = format!("{FILES}/quarters.png");
        let mut prefetch = |uri: &str| {
            let (sender, done) = channel();
            loader.prefetch(source(uri), move |is_kept| sender.send(is_kept).unwrap());
            done.recv().unwrap()
        };
        assert_eq!(prefetch(&uri), Ok(true));
        let error = prefetch("http://127.0.0.1:1/a.png?token=secret").unwrap_err();
        assert!(
            error.contains("http://127.0.0.1:1/a.png: ") && error.contains("refused"),
            "{error}"
        );

        let query = |loader: &ImageLoader| {
            let (sender, found) = channel();
            let uris = vec![uri.clone(), "http://127.0.0.1:1/a.png".to_owned()];
            loader.query(uris, move |images| sender.send(images).unwrap());
            found.recv().unwrap()
        };
        assert_eq!(query(&loader), []);
        let shown = loader.load(request(&uri, 20));
        loaded.recv().unwrap();
        let expected = CachedImage {
            uri: uri.clone(),
            is_in_memory: true,
            is_on_disk: false,
        };
        assert_eq!(query(&loader), [expected]);
        drop(shown);
        assert_eq!(query(&loader), []);
    }

    #[test]
    fn says_why_an_image_is_missing() {
        for (uri, reason) in [
            ("square.png", "its address is wrong"),
            ("content://a", "`content:`"),
            ("data:image/png;base64,?", "Base64"),
            (FILES, "isn't a file"),
        ] {
            let error = read(uri).unwrap_err();
            assert!(error.contains(reason), "{uri}: {error}");
        }
        assert!(read(&format!("{FILES}/missing.png")).is_err());
        let error = describe("https://example.com/a.png?token=secret", "a reason");
        assert_eq!(
            error,
            "Failed to load the image https://example.com/a.png: a reason"
        );
    }

    #[test]
    fn downloads_once_for_all_uses() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let uri = format!("http://{}/a.png", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            // An empty line ends the request.
            let _ = BufReader::new(&connection)
                .lines()
                .take_while(|line| !line.as_ref().unwrap().is_empty())
                .count();
            let file = fs::read(format!("{FILES}/quarters.png")).unwrap();
            let start = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", file.len());
            connection.write_all(start.as_bytes()).unwrap();
            connection.write_all(&file).unwrap();
            // It answers nobody else.
        });
        let (mut loader, loaded) = loader();
        let small = loader.load(request(&uri, 20));
        loaded.recv().unwrap();
        server.join().unwrap();
        assert_eq!(small.result().unwrap().unwrap().pixels.width, 20);
        let large = loader.load(request(&uri, 40));
        loaded.recv().unwrap();
        assert_eq!(large.result().unwrap().unwrap().pixels.width, 40);
        let (sender, size) = channel();
        loader.measure(source(&uri), move |size| sender.send(size).unwrap());
        assert_eq!(size.recv().unwrap(), Ok((40, 20)));
    }
}
