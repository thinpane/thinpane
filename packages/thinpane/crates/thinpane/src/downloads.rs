//! Gets images that aren't in files: from the web, and from blobs.

use std::{
    collections::HashMap,
    mem,
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant, SystemTime},
};

use bytes::Bytes;
use thinpane_cache::{Cache, Found, Key};
use thinpane_network::{Client, Event, Request, Sending};
use thinpane_runtime::{Blob, Blobs, CacheMode, ImageSource};
use url::Url;

use crate::{
    image_loader::{Failure, MAX_FILE_BYTES, TOO_LARGE},
    visibility::{Visibility, most_needed},
    workers::Workers,
};

/// How many images a server is asked for at once, like in browsers.
const MAX_PER_SERVER: usize = 6;

/// How often the app is told how much was downloaded.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

type Job = Box<dyn FnOnce(Result<Bytes, Failure>) + Send>;

/// Shares downloads between those who need the same file.
pub struct Downloads {
    files: HashMap<Arc<ImageSource>, Weak<Download>>,
    blobs: Blobs,
    shared: Arc<Shared>,
}

/// A file from the web or a blob. It's only in memory if it isn't on disk, and only
/// as long as this is. It isn't downloaded any further once this is gone.
pub struct Download {
    source: Arc<ImageSource>,
    /// Empty for a blob.
    server: String,
    /// Nothing if it's never on disk.
    key: Option<Key>,
    shared: Arc<Shared>,
    pub visibility: Arc<Visibility>,
    progress: Mutex<Option<Progress>>,
    state: Mutex<State>,
}

/// How many bytes there are of a file whose size is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub loaded: u64,
    pub total: u64,
}

enum State {
    Unfinished(Unfinished),
    InMemory(Result<Bytes, Failure>),
    OnDisk,
}

#[derive(Default)]
struct Unfinished {
    /// Nothing while it's looked for on disk, or waits for its turn.
    running: Option<(Sending, Turn)>,
    /// On disk, but the server has to say whether it's still the same.
    expired: Option<Found>,
    waiting: Vec<Job>,
}

/// Where a file came from.
enum Origin {
    Disk,
    /// With what it takes to put it on disk.
    Elsewhere(Option<Answer>),
}

struct Shared {
    client: Arc<Client>,
    cache: Option<Arc<Cache>>,
    /// One thread uses the disk, so that nothing else waits for it.
    disk: Workers,
    on_progress: Box<dyn Fn() + Send + Sync>,
    /// Those that are busy.
    by_server: Mutex<HashMap<String, Queue>>,
}

#[derive(Default)]
struct Queue {
    running: usize,
    waiting: Vec<(Arc<Visibility>, Weak<Download>)>,
}

/// The right to download from a server. The next one gets it once this is gone.
struct Turn {
    shared: Arc<Shared>,
    server: String,
}

impl Downloads {
    /// `on_progress` is called on another thread, now and then while a file is
    /// downloaded, and once all of it is there.
    pub fn new(
        client: Arc<Client>,
        blobs: Blobs,
        cache: Option<Cache>,
        on_progress: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            files: HashMap::new(),
            blobs,
            shared: Arc::new(Shared {
                client,
                cache: cache.map(Arc::new),
                disk: Workers::new("cache", 1),
                on_progress: Box::new(on_progress),
                by_server: Mutex::default(),
            }),
        }
    }

    /// Starts to download an image, unless it's on disk. A blob is there at once, if it isn't
    /// in a file. Returns nothing if it's neither.
    pub fn get(&mut self, source: &Arc<ImageSource>) -> Option<Arc<Download>> {
        let is_blob = source.uri.starts_with("blob:");
        let server = server(&source.uri);
        if server.is_none() && !is_blob {
            return None;
        }
        let running = self.files.get(source).and_then(Weak::upgrade);
        // One that failed can work the next time.
        if let Some(download) = running.filter(|download| !download.has_failed()) {
            return Some(download);
        }
        self.files.retain(|_, file| file.strong_count() > 0);
        // The app can let go of the blob from here on.
        let blob = is_blob.then(|| self.blobs.open(&source.uri));
        let (state, in_file) = match blob {
            Some(Ok(Blob::Memory(data))) => (State::InMemory(Ok(data)), None),
            Some(Ok(blob)) => (State::Unfinished(Unfinished::default()), Some(blob)),
            Some(Err(reason)) => (State::InMemory(Err(reason.into())), None),
            None => (State::Unfinished(Unfinished::default()), None),
        };
        let download = Arc::new(Download {
            source: source.clone(),
            server: server.unwrap_or_default(),
            key: key(source),
            shared: self.shared.clone(),
            visibility: Arc::default(),
            progress: Mutex::default(),
            state: Mutex::new(state),
        });
        self.files.insert(source.clone(), Arc::downgrade(&download));
        if let Some(blob) = in_file {
            download.read(blob);
        } else if !is_blob {
            download.look_up(false);
        }
        Some(download)
    }

    /// Finds out which addresses are on disk. The job runs on another thread.
    pub fn find_on_disk(
        &self,
        uris: Vec<String>,
        job: impl FnOnce(Vec<(String, bool)>) + Send + 'static,
    ) {
        let cache = self.shared.cache.clone();
        self.shared.disk.run(move || {
            let is_on_disk = |uri: &str| {
                let (Some(cache), Some(_)) = (&cache, server(uri)) else {
                    return false;
                };
                Key::new(uri, &[]).is_some_and(|key| cache.contains(&key))
            };
            let find = |uri: String| {
                let is_on_disk = is_on_disk(&uri);
                (uri, is_on_disk)
            };
            job(uris.into_iter().map(find).collect());
        });
    }
}

/// Which server an address is on, if it's on the web.
fn server(uri: &str) -> Option<String> {
    // Those with the image in them can be very long, so they aren't parsed.
    let (scheme, _) = uri.split_once(':')?;
    if !["http", "https"]
        .iter()
        .any(|web| scheme.eq_ignore_ascii_case(web))
    {
        return None;
    }
    Some(Url::parse(uri).ok()?.origin().ascii_serialization())
}

/// What to look for on disk. Only plain requests can be there.
fn key(source: &ImageSource) -> Option<Key> {
    let is_plain = matches!(source.method.as_str(), "" | "GET") && source.body.is_empty();
    let is_web = server(&source.uri).is_some();
    (is_plain && is_web).then(|| Key::new(&source.uri, &headers(source)))?
}

fn headers(source: &ImageSource) -> Vec<(String, String)> {
    source
        .headers
        .iter()
        .map(|header| (header.name.clone(), header.value.clone()))
        .collect()
}

impl Shared {
    /// Starts to download a file, or lets it wait for its turn.
    fn add(self: &Arc<Self>, download: &Arc<Download>) {
        let server = &download.server;
        {
            let mut queues = self.by_server.lock().unwrap();
            let queue = queues.entry(server.clone()).or_default();
            if queue.running == MAX_PER_SERVER {
                let visibility = download.visibility.clone();
                queue.waiting.push((visibility, Arc::downgrade(download)));
                return;
            }
            queue.running += 1;
        }
        download.start(Turn {
            shared: self.clone(),
            server: server.clone(),
        });
    }

    /// Ends a turn. Returns whose it is next.
    fn next(&self, server: &str) -> Option<Arc<Download>> {
        let mut queues = self.by_server.lock().unwrap();
        let queue = queues.get_mut(server).expect("it's this one's turn");
        loop {
            let needs = queue
                .waiting
                .iter()
                .map(|(visibility, _)| visibility.need());
            let Some(place) = most_needed(needs) else {
                break;
            };
            let (_, download) = queue.waiting.remove(place);
            // Maybe nobody needs it any more.
            if let Some(download) = download.upgrade() {
                return Some(download);
            }
        }
        queue.running -= 1;
        if queue.running == 0 {
            queues.remove(server);
        }
        None
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Some(download) = self.shared.next(&self.server) {
            download.start(Self {
                shared: self.shared.clone(),
                server: mem::take(&mut self.server),
            });
        }
    }
}

impl Download {
    /// Nothing before it starts, or if the server doesn't say how much there is.
    pub fn progress(&self) -> Option<Progress> {
        *self.progress.lock().unwrap()
    }

    fn has_failed(&self) -> bool {
        matches!(*self.state.lock().unwrap(), State::InMemory(Err(_)))
    }

    /// Runs a job with the file, or why there's none, maybe on another thread.
    pub fn then(self: &Arc<Self>, job: impl FnOnce(Result<Bytes, Failure>) + Send + 'static) {
        let mut state = self.state.lock().unwrap();
        match &mut *state {
            State::Unfinished(unfinished) => unfinished.waiting.push(Box::new(job)),
            State::InMemory(result) => {
                let result = result.clone();
                drop(state);
                job(result);
            }
            State::OnDisk => {
                *state = State::Unfinished(Unfinished {
                    waiting: vec![Box::new(job)],
                    ..Unfinished::default()
                });
                drop(state);
                // It was good enough to be shown, and still is.
                self.look_up(true);
            }
        }
    }

    /// Runs a job once the file is on disk, or can't be. It's told which.
    pub fn then_on_disk(
        self: &Arc<Self>,
        job: impl FnOnce(Result<bool, Failure>) + Send + 'static,
    ) {
        let download = self.clone();
        self.then(move |file| {
            if let Err(failure) = file {
                return job(Err(failure));
            }
            // It's stored before this runs.
            let shared = download.shared.clone();
            shared.disk.run(move || {
                let is_on_disk = matches!(*download.state.lock().unwrap(), State::OnDisk);
                drop(download);
                job(Ok(is_on_disk));
            });
        });
    }

    /// Reads a blob that's in a file.
    fn read(self: &Arc<Self>, blob: Blob) {
        let download = Arc::downgrade(self);
        self.shared.disk.run(move || {
            // Maybe nobody needs it any more.
            if let Some(download) = download.upgrade() {
                let file = if blob.size() > MAX_FILE_BYTES {
                    Err(TOO_LARGE.to_owned())
                } else {
                    blob.read()
                };
                download.finish(file.map_err(Failure::from), Origin::Elsewhere(None));
            }
        });
    }

    /// Looks for the file on disk before it's downloaded, unless the app doesn't want
    /// that. One that was used already is still good enough.
    fn look_up(self: &Arc<Self>, was_used: bool) {
        let mode = self.source.cache;
        if mode == CacheMode::Reload && !was_used {
            return self.shared.add(self);
        }
        let (Some(cache), Some(key)) = (&self.shared.cache, &self.key) else {
            return self.miss();
        };
        let accepts_expired =
            was_used || matches!(mode, CacheMode::ForceCache | CacheMode::OnlyIfCached);
        let (cache, key) = (cache.clone(), key.clone());
        let download = Arc::downgrade(self);
        self.shared.disk.run(move || {
            // Maybe nobody needs it any more.
            let Some(download) = download.upgrade() else {
                return;
            };
            match cache.find(&key, SystemTime::now()) {
                Some(found) if found.is_fresh || accepts_expired => {
                    download.finish(Ok(found.file), Origin::Disk);
                }
                found => {
                    if let State::Unfinished(state) = &mut *download.state.lock().unwrap() {
                        state.expired = found.filter(|found| !found.validators.is_empty());
                    }
                    download.miss();
                }
            }
        });
    }

    /// Downloads what isn't on disk.
    fn miss(self: &Arc<Self>) {
        if self.source.cache == CacheMode::OnlyIfCached {
            let failure = "it isn't on disk, and may not be downloaded".into();
            return self.finish(Err(failure), Origin::Elsewhere(None));
        }
        self.shared.add(self);
    }

    fn start(self: &Arc<Self>, turn: Turn) {
        // It can finish before `running` is set, and waits for that.
        let mut state = self.state.lock().unwrap();
        let State::Unfinished(unfinished) = &mut *state else {
            unreachable!("nothing else finishes it");
        };
        let expired = unfinished.expired.take();
        let request = self.request(expired.as_ref());
        let mut receiver = Receiver::new(&request.url, expired);
        let download = Arc::downgrade(self);
        let sending = turn.shared.client.send(request, move |event| {
            let received = receiver.receive(event);
            let Some(download) = download.upgrade() else {
                return;
            };
            match received {
                Received::Nothing => {}
                Received::Part(progress) => {
                    *download.progress.lock().unwrap() = Some(progress);
                    (download.shared.on_progress)();
                }
                Received::Failed(failure) => {
                    download.finish(Err(failure), Origin::Elsewhere(None));
                }
                Received::All(file, answer) => {
                    download.finish(Ok(file), Origin::Elsewhere(answer));
                }
            }
        });
        unfinished.running = Some((sending, turn));
    }

    fn request(&self, expired: Option<&Found>) -> Request {
        let source = &*self.source;
        let mut request = Request::get(source.uri.as_str());
        if !source.method.is_empty() {
            request.method.clone_from(&source.method);
        }
        request.headers = headers(source);
        if let Some(expired) = expired {
            request.headers.extend_from_slice(&expired.validators);
        }
        request.body = source.body.clone().into();
        request
    }

    fn finish(self: &Arc<Self>, result: Result<Bytes, Failure>, origin: Origin) {
        let mut state = self.state.lock().unwrap();
        // What still arrives of a file that failed doesn't matter.
        if !matches!(*state, State::Unfinished(_)) {
            return;
        }
        let finished = match &origin {
            Origin::Disk => State::OnDisk,
            Origin::Elsewhere(_) => State::InMemory(result.clone()),
        };
        let State::Unfinished(Unfinished {
            running, waiting, ..
        }) = mem::replace(&mut *state, finished)
        else {
            return;
        };
        drop(state);
        // The next one can start while this one is decoded.
        drop(running);
        if let (Ok(file), Origin::Elsewhere(Some(answer))) = (&result, origin) {
            self.store(file.clone(), answer);
        }
        for job in waiting {
            job(result.clone());
        }
    }

    /// Puts it on disk if that's allowed, and then lets go of what's in memory.
    fn store(self: &Arc<Self>, file: Bytes, answer: Answer) {
        let (Some(cache), Some(key)) = (&self.shared.cache, &self.key) else {
            return;
        };
        let (cache, key) = (cache.clone(), key.clone());
        let download = Arc::downgrade(self);
        self.shared.disk.run(move || {
            let is_on_disk = match &answer.expired {
                Some(expired) => {
                    cache.renew(&key, expired, &answer.headers, answer.time);
                    true
                }
                None => cache.store(&key, &answer.headers, &file, answer.time),
            };
            if is_on_disk && let Some(download) = download.upgrade() {
                let mut state = download.state.lock().unwrap();
                if matches!(*state, State::InMemory(Ok(_))) {
                    *state = State::OnDisk;
                }
            }
        });
    }
}

/// Collects a file.
struct Receiver {
    url: String,
    file: Vec<u8>,
    total: Option<u64>,
    reported: Instant,
    expired: Option<Found>,
    answer: Option<Answer>,
}

/// What a server said about a file that can be on disk.
struct Answer {
    headers: Vec<(String, String)>,
    time: SystemTime,
    /// The file that's on disk, if it's still the same.
    expired: Option<Found>,
}

enum Received {
    Nothing,
    /// It's time to tell the app.
    Part(Progress),
    All(Bytes, Option<Answer>),
    Failed(Failure),
}

impl Receiver {
    fn new(url: &str, expired: Option<Found>) -> Self {
        Self {
            url: url.to_owned(),
            file: Vec::new(),
            total: None,
            reported: Instant::now(),
            expired,
            answer: None,
        }
    }

    fn receive(&mut self, event: Event) -> Received {
        match event {
            Event::Sent { .. } => Received::Nothing,
            Event::Response(response) => {
                let expired = self.expired.take().filter(|_| response.status == 304);
                if !(200..300).contains(&response.status) && expired.is_none() {
                    return Received::Failed(Failure {
                        reason: format!("the server answered with {}", response.status),
                        status: response.status,
                    });
                }
                // The headers are about where a redirect led, and the redirect
                // itself can change at any time.
                let is_about_it = response.status == 200 && is_same(&self.url, &response.url);
                if is_about_it || expired.is_some() {
                    self.answer = Some(Answer {
                        headers: response.headers,
                        time: SystemTime::now(),
                        expired,
                    });
                }
                self.total = response.length;
                self.reported = Instant::now();
                limit(response.length.unwrap_or(0))
            }
            Event::Data(data) => {
                self.file.extend_from_slice(&data);
                let loaded = self.file.len() as u64;
                match self.total {
                    Some(total)
                        if loaded == total || self.reported.elapsed() >= PROGRESS_INTERVAL =>
                    {
                        self.reported = Instant::now();
                        Received::Part(Progress { loaded, total })
                    }
                    _ => limit(loaded),
                }
            }
            Event::Done => {
                let answer = self.answer.take();
                let expired = answer.as_ref().and_then(|answer| answer.expired.as_ref());
                let file = if let Some(expired) = expired {
                    expired.file.clone()
                } else {
                    self.file.shrink_to_fit();
                    mem::take(&mut self.file).into()
                };
                Received::All(file, answer)
            }
            Event::Failed(error) => Received::Failed(error.to_string().into()),
        }
    }
}

/// Whether two addresses are the same for a server.
fn is_same(first: &str, second: &str) -> bool {
    let parse = |url| {
        let mut url = Url::parse(url).ok()?;
        url.set_fragment(None);
        Some(url)
    };
    parse(first) == parse(second)
}

fn limit(bytes: u64) -> Received {
    if bytes > MAX_FILE_BYTES {
        return Received::Failed(TOO_LARGE.into());
    }
    Received::Nothing
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        process,
        sync::mpsc::{self, Sender, channel},
        thread,
        time::Duration,
    };

    use thinpane_runtime::HttpHeader;

    use super::*;
    use crate::visibility::FrameCount;

    /// Longer than anything here takes.
    const LONG: Duration = Duration::from_secs(20);
    /// Long enough for what shouldn't happen.
    const SHORT: Duration = Duration::from_millis(200);

    /// A request that waits for its answer, with its first line and headers.
    struct Asked {
        request: String,
        connection: TcpStream,
    }

    impl Asked {
        fn answer(mut self, status: &str, body: &str) {
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n{body}"
            );
            self.connection.write_all(answer.as_bytes()).unwrap();
        }

        /// Waits until the client leaves.
        fn wait_for_end(mut self) {
            self.connection.set_read_timeout(Some(LONG)).unwrap();
            assert_eq!(self.connection.read(&mut [0]).unwrap(), 0);
        }
    }

    /// A server that passes on what it's asked. Returns its address.
    fn serve() -> (String, mpsc::Receiver<Asked>) {
        let (sender, asked): (Sender<Asked>, _) = channel();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for connection in listener.incoming() {
                let connection = connection.unwrap();
                let request = BufReader::new(&connection)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                let _ = sender.send(Asked {
                    request,
                    connection,
                });
            }
        });
        (format!("http://{address}"), asked)
    }

    fn source(uri: String) -> Arc<ImageSource> {
        Arc::new(ImageSource {
            uri,
            ..ImageSource::default()
        })
    }

    fn downloads() -> Downloads {
        Downloads::new(Arc::default(), Blobs::default(), None, || {})
    }

    fn wait(download: &Arc<Download>) -> Result<Bytes, Failure> {
        let (sender, done) = channel();
        download.then(move |result| sender.send(result).unwrap());
        done.recv_timeout(LONG).unwrap()
    }

    /// Lets go of a download, which the thread that got it can still have for a moment.
    fn wait_until_gone(download: Arc<Download>) {
        let gone = Arc::downgrade(&download);
        drop(download);
        while gone.strong_count() > 0 {
            thread::yield_now();
        }
    }

    #[test]
    fn shares_files_until_the_last_is_gone() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let first = downloads.get(&source(format!("{server}/a"))).unwrap();
        let same = downloads.get(&source(format!("{server}/a"))).unwrap();
        assert!(Arc::ptr_eq(&first, &same));
        asked.recv_timeout(LONG).unwrap().answer("200 OK", "file");
        assert_eq!(wait(&first), Ok("file".into()));
        // Also once it's there.
        let later = downloads.get(&source(format!("{server}/a"))).unwrap();
        assert_eq!(wait(&later), Ok("file".into()));
        assert!(asked.recv_timeout(SHORT).is_err());

        drop((first, same));
        wait_until_gone(later);
        let _again = downloads.get(&source(format!("{server}/a"))).unwrap();
        asked.recv_timeout(LONG).unwrap();
    }

    #[test]
    fn reports_progress() {
        let (server, asked) = serve();
        let (sender, progressed) = channel();
        let mut downloads = Downloads::new(Arc::default(), Blobs::default(), None, move || {
            sender.send(()).unwrap()
        });
        let download = downloads.get(&source(server.clone())).unwrap();
        let mut answer = asked.recv_timeout(LONG).unwrap().connection;
        let start = b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 5\r\n\r\n";
        answer.write_all(start).unwrap();
        assert_eq!(download.progress(), None);
        // Longer than between two reports.
        for (part, loaded) in [(b"ab", 2), (b"cd", 4)] {
            thread::sleep(PROGRESS_INTERVAL * 2);
            answer.write_all(part).unwrap();
            progressed.recv_timeout(LONG).unwrap();
            assert_eq!(download.progress(), Some(Progress { loaded, total: 5 }));
        }
        // The end doesn't wait.
        answer.write_all(b"e").unwrap();
        wait(&download).unwrap();
        progressed.try_recv().unwrap();
        let all = Progress {
            loaded: 5,
            total: 5,
        };
        assert_eq!(download.progress(), Some(all));

        // Without a size, there's nothing to compare with.
        let unknown = downloads.get(&source(format!("{server}/a"))).unwrap();
        let mut answer = asked.recv_timeout(LONG).unwrap().connection;
        answer.write_all(b"HTTP/1.1 200 OK\r\n\r\nfile").unwrap();
        drop(answer);
        assert_eq!(wait(&unknown), Ok("file".into()));
        assert!(progressed.try_recv().is_err());
        assert_eq!(unknown.progress(), None);
    }

    #[test]
    fn sends_what_the_source_says() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let plain = source(server);
        let source = Arc::new(ImageSource {
            method: "POST".to_owned(),
            headers: vec![HttpHeader {
                name: "X-Name".to_owned(),
                value: "value".to_owned(),
            }],
            body: "body".to_owned(),
            ..(*plain).clone()
        });
        let _download = downloads.get(&source).unwrap();
        let request = asked.recv_timeout(LONG).unwrap().request.to_lowercase();
        assert!(request.starts_with("post / "), "{request}");
        assert!(request.contains("\nx-name: value"), "{request}");
        assert!(request.contains("\ncontent-length: 4"), "{request}");
        // It's another file without them.
        let _plain = downloads.get(&plain).unwrap();
        let request = asked.recv_timeout(LONG).unwrap().request;
        assert!(request.starts_with("GET / "), "{request}");
    }

    #[test]
    fn stops_when_nobody_needs_it() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let download = downloads.get(&source(server)).unwrap();
        let running = asked.recv_timeout(LONG).unwrap();
        drop(download);
        running.wait_for_end();
    }

    #[test]
    fn asks_a_server_for_a_few_at_once() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let mut get = |server: &str, index| {
            let source = source(format!("{server}/{index}"));
            downloads.get(&source).unwrap()
        };
        let mut waiting: Vec<_> = (0..MAX_PER_SERVER + 4)
            .map(|index| get(&server, index))
            .collect();
        let mut running: Vec<_> = (0..MAX_PER_SERVER)
            .map(|_| asked.recv_timeout(LONG).unwrap())
            .collect();
        assert!(asked.recv_timeout(SHORT).is_err());

        // Others don't wait for this server.
        let (other, asked_other) = serve();
        let _other = get(&other, 0);
        asked_other.recv_timeout(LONG).unwrap();

        // One that nobody needs any more is skipped.
        waiting.remove(MAX_PER_SERVER);
        running.pop().unwrap().answer("200 OK", "");
        let next = asked.recv_timeout(LONG).unwrap();
        let expected = format!("GET /{} ", MAX_PER_SERVER + 1);
        assert!(next.request.starts_with(&expected), "{}", next.request);
        assert!(asked.recv_timeout(SHORT).is_err());

        // One that fails or stops also makes room. The last is the only one on screen.
        waiting
            .last()
            .unwrap()
            .visibility
            .see(&FrameCount::default());
        next.answer("404 Not Found", "");
        let next = asked.recv_timeout(LONG).unwrap();
        let expected = format!("GET /{} ", MAX_PER_SERVER + 3);
        assert!(next.request.starts_with(&expected), "{}", next.request);
        waiting.clear();
        for connection in running {
            connection.wait_for_end();
        }
    }

    #[test]
    fn says_what_went_wrong_and_tries_again() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let missing = downloads.get(&source(server.clone())).unwrap();
        let answer = asked.recv_timeout(LONG).unwrap();
        answer.answer("404 Not Found", "not an image");
        let failure = wait(&missing).unwrap_err();
        assert_eq!(failure.status, 404);

        let again = downloads.get(&source(server.clone())).unwrap();
        let mut answer = asked.recv_timeout(LONG).unwrap();
        let start = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            MAX_FILE_BYTES + 1
        );
        answer.connection.write_all(start.as_bytes()).unwrap();
        let failure = wait(&again).unwrap_err();
        assert_eq!(failure, TOO_LARGE.into());
        answer.wait_for_end();

        // Nobody listens there.
        let closed = downloads.get(&source("http://127.0.0.1:1".to_owned()));
        let failure = wait(&closed.unwrap()).unwrap_err();
        assert!(failure.reason.contains("refused"), "{failure:?}");
        assert_eq!(failure.status, 0);
    }

    /// An empty folder.
    fn folder(name: &str) -> PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../target/tmp/downloads")
            .join(name);
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    /// Like an app that starts with these files on disk.
    fn downloads_in(folder: &Path) -> Downloads {
        let cache = Cache::new(folder.to_owned(), 1_000_000);
        Downloads::new(Arc::default(), Blobs::default(), Some(cache), || {})
    }

    #[test]
    fn keeps_files_on_disk() {
        let folder = folder("kept");
        let new = || downloads_in(&folder);
        // Once it's on disk, it isn't in memory any more.
        let wait_for_disk = |download: &Arc<Download>| {
            let start = Instant::now();
            while !matches!(*download.state.lock().unwrap(), State::OnDisk) {
                assert!(start.elapsed() < LONG);
                thread::yield_now();
            }
        };
        let (server, asked) = serve();
        let get = |downloads: &mut Downloads, path| {
            let source = source(format!("{server}/{path}"));
            downloads.get(&source).unwrap()
        };
        let next = || asked.recv_timeout(LONG).unwrap();

        let mut downloads = new();
        let fresh = get(&mut downloads, "fresh");
        next().answer("200 OK\r\nCache-Control: max-age=1000", "fresh");
        assert_eq!(wait(&fresh), Ok("fresh".into()));
        wait_for_disk(&fresh);
        let checked = get(&mut downloads, "checked");
        next().answer("200 OK\r\nETag: \"1\"", "checked");
        wait_for_disk(&checked);
        // It's read again while something shows it, without asking the server.
        assert_eq!(wait(&checked), Ok("checked".into()));

        // The app starts again.
        let mut downloads = new();
        assert_eq!(wait(&get(&mut downloads, "fresh")), Ok("fresh".into()));
        let same = get(&mut downloads, "checked");
        let request = next();
        assert!(
            request
                .request
                .to_lowercase()
                .contains("if-none-match: \"1\""),
            "{}",
            request.request
        );
        request.answer("304 Not Modified", "");
        assert_eq!(wait(&same), Ok("checked".into()));

        let mut downloads = new();
        let changed = get(&mut downloads, "checked");
        next().answer("200 OK\r\nETag: \"2\"", "changed");
        assert_eq!(wait(&changed), Ok("changed".into()));
        wait_for_disk(&changed);
        // It's downloaded again when it's gone from the disk.
        fs::remove_dir_all(&folder).unwrap();
        let (sender, done) = channel();
        changed.then(move |result| sender.send(result).unwrap());
        next().answer("200 OK", "again");
        assert_eq!(done.recv_timeout(LONG).unwrap(), Ok("again".into()));
        assert_eq!(wait(&changed), Ok("again".into()));

        // The answer isn't about the address that was asked for.
        let moved = get(&mut downloads, "moved");
        next().answer("302 Found\r\nLocation: /elsewhere", "");
        next().answer("200 OK\r\nCache-Control: max-age=1000", "moved");
        assert_eq!(wait(&moved), Ok("moved".into()));
        let mut downloads = new();
        let _moved = get(&mut downloads, "moved");
        next();
    }

    #[test]
    fn uses_the_disk_as_the_app_says() {
        let folder = folder("modes");
        let (server, asked) = serve();
        // Each time like in an app that just started.
        let get = |path: &str, cache| {
            let plain = source(format!("{server}/{path}"));
            let source = ImageSource {
                cache,
                ..(*plain).clone()
            };
            downloads_in(&folder).get(&Arc::new(source)).unwrap()
        };
        let wait_for_disk = |download: Arc<Download>| {
            let (sender, done) = channel();
            download.then_on_disk(move |is_on_disk| sender.send(is_on_disk).unwrap());
            done.recv_timeout(LONG).unwrap()
        };
        let answer = |headers: &str, body: &str| {
            let request = asked.recv_timeout(LONG).unwrap();
            assert!(!request.request.to_lowercase().contains("if-none-match"));
            request.answer(&format!("200 OK\r\n{headers}"), body);
        };

        let missing = wait(&get("a", CacheMode::OnlyIfCached)).unwrap_err();
        assert!(missing.reason.contains("isn't on disk"), "{missing:?}");
        // It's too old at once.
        let old = "Cache-Control: max-age=0\r\nETag: \"1\"";
        let first = get("a", CacheMode::ForceCache);
        answer(old, "first");
        assert_eq!(wait_for_disk(first), Ok(true));
        for mode in [CacheMode::ForceCache, CacheMode::OnlyIfCached] {
            assert_eq!(wait(&get("a", mode)), Ok("first".into()));
        }
        assert!(asked.try_recv().is_err());

        let reloaded = get("a", CacheMode::Reload);
        answer("Cache-Control: max-age=1000", "second");
        assert_eq!(wait_for_disk(reloaded), Ok(true));
        assert_eq!(wait(&get("a", CacheMode::Default)), Ok("second".into()));
        let again = get("a", CacheMode::Reload);
        answer("Cache-Control: no-store", "third");
        assert_eq!(wait(&again), Ok("third".into()));

        // This one may not be kept.
        let private = get("b", CacheMode::Default);
        answer("Cache-Control: no-store", "private");
        assert_eq!(wait_for_disk(private), Ok(false));
        let failed = get("c", CacheMode::Default);
        asked
            .recv_timeout(LONG)
            .unwrap()
            .answer("404 Not Found", "");
        assert_eq!(wait_for_disk(failed).unwrap_err().status, 404);

        let uris = ["/a", "/b", "/c"].map(|path| format!("{server}{path}"));
        let (sender, found) = channel();
        downloads_in(&folder).find_on_disk(uris.to_vec(), move |uris| sender.send(uris).unwrap());
        let [a, b, c] = uris;
        assert_eq!(
            found.recv_timeout(LONG).unwrap(),
            [(a, true), (b, false), (c, false)]
        );
    }

    #[test]
    fn opens_blobs() {
        let blobs = Blobs::default();
        let id = blobs.add(b"<file>".to_vec());
        let mut downloads = Downloads::new(Arc::default(), blobs.clone(), None, || {});
        let slice = source(format!("blob:{id}?offset=1&size=4"));
        let download = downloads.get(&slice).unwrap();
        // It stays while something shows it, also at other sizes.
        blobs.remove(&id);
        let same = downloads.get(&slice).unwrap();
        assert_eq!(wait(&same), Ok("file".into()));
        drop((download, same));
        let gone = downloads.get(&slice).unwrap();
        let failure = wait(&gone).unwrap_err();
        assert!(failure.reason.contains("closed"), "{failure:?}");

        let path = env::temp_dir().join(format!("thinpane-blob-{}", process::id()));
        fs::write(&path, "<file>").unwrap();
        let (id, size) = blobs.add_file(path.clone());
        assert_eq!(size, 6);
        let slice = source(format!("blob:{id}?offset=1&size=4"));
        let download = downloads.get(&slice).unwrap();
        assert_eq!(wait(&download), Ok("file".into()));
        wait_until_gone(download);
        fs::remove_file(path).unwrap();
        let failure = wait(&downloads.get(&slice).unwrap()).unwrap_err();
        assert!(failure.reason.contains("thinpane-blob"), "{failure:?}");

        let wrong = downloads.get(&source("blob:a".to_owned())).unwrap();
        assert_eq!(wait(&wrong).unwrap_err(), "its address is wrong".into());
    }

    #[test]
    fn leaves_other_addresses_alone() {
        for uri in ["", "/a.png", "file:///a.png", "data:,http://a", "http://"] {
            assert!(downloads().get(&source(uri.to_owned())).is_none(), "{uri}");
        }
        assert_eq!(server("HTTPS://A.b:443/c").unwrap(), "https://a.b");
    }
}
