//! Downloads images.

use std::{
    collections::{HashMap, VecDeque},
    mem,
    sync::{Arc, Mutex, OnceLock, Weak},
};

use network::{Client, Event, Request, Sending};
use runtime::ImageSource;
use url::Url;

use crate::image_loader::{Failure, MAX_FILE_BYTES};

/// How many images a server is asked for at once, like in browsers.
const MAX_PER_SERVER: usize = 6;

type Job = Box<dyn FnOnce() + Send>;

/// Shares downloads between those who need the same file.
pub struct Downloads {
    files: HashMap<Arc<ImageSource>, Weak<Download>>,
    queues: Arc<Queues>,
}

/// A file from the web. It stays in memory as long as this does, and isn't
/// downloaded any further once it's gone.
pub struct Download {
    source: Arc<ImageSource>,
    result: OnceLock<Result<Vec<u8>, Failure>>,
    /// Empty once there's a result.
    unfinished: Mutex<Unfinished>,
}

#[derive(Default)]
struct Unfinished {
    /// Nothing while it waits for its turn.
    running: Option<(Sending, Turn)>,
    waiting: Vec<Job>,
}

struct Queues {
    client: Arc<Client>,
    /// Those that are busy.
    by_server: Mutex<HashMap<String, Queue>>,
}

#[derive(Default)]
struct Queue {
    running: usize,
    waiting: VecDeque<Weak<Download>>,
}

/// The right to download from a server. The next one gets it once this is gone.
struct Turn {
    queues: Arc<Queues>,
    server: String,
}

impl Downloads {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            files: HashMap::new(),
            queues: Arc::new(Queues {
                client,
                by_server: Mutex::default(),
            }),
        }
    }

    /// Starts to download an image. Returns nothing if it isn't from the web.
    pub fn get(&mut self, source: &Arc<ImageSource>) -> Option<Arc<Download>> {
        let server = server(&source.uri)?;
        let running = self.files.get(source).and_then(Weak::upgrade);
        // One that failed can work the next time.
        if let Some(download) = running.filter(|download| !download.has_failed()) {
            return Some(download);
        }
        self.files.retain(|_, file| file.strong_count() > 0);
        let download = Arc::new(Download {
            source: source.clone(),
            result: OnceLock::new(),
            unfinished: Mutex::default(),
        });
        self.files.insert(source.clone(), Arc::downgrade(&download));
        self.queues.add(server, &download);
        Some(download)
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

impl Queues {
    fn add(self: &Arc<Self>, server: String, download: &Arc<Download>) {
        {
            let mut queues = self.by_server.lock().unwrap();
            let queue = queues.entry(server.clone()).or_default();
            if queue.running == MAX_PER_SERVER {
                queue.waiting.push_back(Arc::downgrade(download));
                return;
            }
            queue.running += 1;
        }
        download.start(Turn {
            queues: self.clone(),
            server,
        });
    }

    /// Ends a turn. Returns whose it is next.
    fn next(&self, server: &str) -> Option<Arc<Download>> {
        let mut queues = self.by_server.lock().unwrap();
        let queue = queues.get_mut(server).expect("it's this one's turn");
        // Maybe nobody needs them any more.
        while let Some(download) = queue.waiting.pop_front() {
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
        if let Some(download) = self.queues.next(&self.server) {
            download.start(Self {
                queues: self.queues.clone(),
                server: mem::take(&mut self.server),
            });
        }
    }
}

impl Download {
    /// Nothing until it's done.
    pub fn result(&self) -> Option<&Result<Vec<u8>, Failure>> {
        self.result.get()
    }

    fn has_failed(&self) -> bool {
        self.result().is_some_and(Result::is_err)
    }

    /// Runs a job once there's a result, maybe on another thread.
    pub fn then(&self, job: impl FnOnce() + Send + 'static) {
        let mut unfinished = self.unfinished.lock().unwrap();
        if self.result().is_none() {
            unfinished.waiting.push(Box::new(job));
            return;
        }
        drop(unfinished);
        job();
    }

    fn start(self: &Arc<Self>, turn: Turn) {
        // It can finish before `running` is set, and waits for that.
        let mut unfinished = self.unfinished.lock().unwrap();
        let download = Arc::downgrade(self);
        let mut file = Vec::new();
        let sending = turn.queues.client.send(self.request(), move |event| {
            if let Some(result) = receive(&mut file, event)
                && let Some(download) = download.upgrade()
            {
                download.finish(result);
            }
        });
        unfinished.running = Some((sending, turn));
    }

    fn request(&self) -> Request {
        let source = &*self.source;
        let mut request = Request::get(source.uri.as_str());
        if !source.method.is_empty() {
            request.method.clone_from(&source.method);
        }
        request.headers = source
            .headers
            .iter()
            .map(|header| (header.name.clone(), header.value.clone()))
            .collect();
        request.body = source.body.clone().into();
        request
    }

    fn finish(&self, result: Result<Vec<u8>, Failure>) {
        let mut unfinished = self.unfinished.lock().unwrap();
        // What still arrives of a file that failed doesn't matter.
        if self.result.set(result).is_err() {
            return;
        }
        let Unfinished { running, waiting } = mem::take(&mut *unfinished);
        drop(unfinished);
        // The next one can start while this one is decoded.
        drop(running);
        for job in waiting {
            job();
        }
    }
}

/// Collects a file. Returns it at the end, or why there's none.
fn receive(file: &mut Vec<u8>, event: Event) -> Option<Result<Vec<u8>, Failure>> {
    let is_too_large = match event {
        Event::Sent { .. } => false,
        Event::Response(response) => {
            if !(200..300).contains(&response.status) {
                return Some(Err(Failure {
                    reason: format!("the server answered with {}", response.status),
                    status: response.status,
                }));
            }
            response
                .length
                .is_some_and(|length| length > MAX_FILE_BYTES)
        }
        Event::Data(data) => {
            file.extend_from_slice(&data);
            file.len() as u64 > MAX_FILE_BYTES
        }
        Event::Done => {
            let mut file = mem::take(file);
            file.shrink_to_fit();
            return Some(Ok(file));
        }
        Event::Failed(error) => return Some(Err(error.to_string().into())),
    };
    is_too_large.then(|| Err("the file is too large".into()))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::mpsc::{Receiver, Sender, channel},
        thread,
        time::Duration,
    };

    use runtime::HttpHeader;

    use super::*;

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
    fn serve() -> (String, Receiver<Asked>) {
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
        Downloads::new(Arc::default())
    }

    fn wait(download: &Arc<Download>) -> Result<Vec<u8>, Failure> {
        let (sender, done) = channel();
        download.then(move || sender.send(()).unwrap());
        done.recv_timeout(LONG).unwrap();
        download.result().unwrap().clone()
    }

    #[test]
    fn shares_files_until_the_last_is_gone() {
        let (server, asked) = serve();
        let mut downloads = downloads();
        let first = downloads.get(&source(format!("{server}/a"))).unwrap();
        let same = downloads.get(&source(format!("{server}/a"))).unwrap();
        assert!(Arc::ptr_eq(&first, &same));
        asked.recv_timeout(LONG).unwrap().answer("200 OK", "file");
        assert_eq!(wait(&first), Ok(b"file".to_vec()));
        // Also once it's there.
        let later = downloads.get(&source(format!("{server}/a"))).unwrap();
        assert_eq!(wait(&later), Ok(b"file".to_vec()));
        assert!(asked.recv_timeout(SHORT).is_err());

        drop((first, same, later));
        let _again = downloads.get(&source(format!("{server}/a"))).unwrap();
        asked.recv_timeout(LONG).unwrap();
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

        // One that fails or stops also makes room.
        next.answer("404 Not Found", "");
        asked.recv_timeout(LONG).unwrap();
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
        assert_eq!(failure, "the file is too large".into());
        answer.wait_for_end();

        // Nobody listens there.
        let closed = downloads.get(&source("http://127.0.0.1:1".to_owned()));
        let failure = wait(&closed.unwrap()).unwrap_err();
        assert!(failure.reason.contains("refused"), "{failure:?}");
        assert_eq!(failure.status, 0);
    }

    #[test]
    fn leaves_other_addresses_alone() {
        for uri in ["", "/a.png", "file:///a.png", "data:,http://a", "http://"] {
            assert!(downloads().get(&source(uri.to_owned())).is_none(), "{uri}");
        }
        assert_eq!(server("HTTPS://A.b:443/c").unwrap(), "https://a.b");
    }
}
