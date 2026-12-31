//! Keeps an app open between scripts of `thinpane drive`. A process in the background has the
//! app and its invisible window, and others send it what to do, one after another.

use std::{
    env,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, BufReader, ErrorKind, PipeReader, Read, Write},
    net::Shutdown,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
    path::Path,
    process::Command,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    net::sockopt::socket_peercred,
    process::getuid,
};

use crate::drive::{Options, Script, close, open};

/// How much of what the app prints is kept while nobody reads it.
const KEPT: usize = 64 * 1024;

/// How long another process has to take what it's told, so that it can't stop everything.
const WRITE_TIME: Duration = Duration::from_secs(5);

/// Where the app of a folder is, if it's open.
pub struct Address(SocketAddr);

impl Address {
    pub fn new(folder: &Path) -> Self {
        // Names have to be short.
        let mut hasher = DefaultHasher::new();
        folder.hash(&mut hasher);
        let user = getuid().as_raw();
        let name = format!("thinpane-drive-{user}-{:016x}", hasher.finish());
        // It isn't a file, so nothing is left of it.
        Self(SocketAddr::from_abstract_name(name).expect("it's short"))
    }

    pub fn of_current_folder() -> io::Result<Self> {
        Ok(Self::new(&env::current_dir()?.canonicalize()?))
    }

    /// Returns nothing if there's another one already.
    pub fn listen(&self) -> io::Result<Option<UnixListener>> {
        match UnixListener::bind_addr(&self.0) {
            Ok(listener) => Ok(Some(listener)),
            Err(error) if error.kind() == ErrorKind::AddrInUse => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Asks for something, and passes on what's printed meanwhile. Returns nothing if no app
    /// is open, or else what came of it.
    pub fn ask(
        &self,
        request: &Request,
        output: &mut impl Write,
        errors: &mut impl Write,
    ) -> io::Result<Option<Result<(), String>>> {
        let mut stream = match UnixStream::connect_addr(&self.0) {
            Ok(stream) => stream,
            Err(error) if error.kind() == ErrorKind::ConnectionRefused => return Ok(None),
            Err(error) => return Err(error),
        };
        if !is_own(&stream) {
            return Err(io::Error::other("another user has it"));
        }
        request.write(&mut stream)?;
        stream.shutdown(Shutdown::Write)?;
        loop {
            let (kind, data) = match read_message(&mut stream) {
                Ok(message) => message,
                Err(error) if error.kind() == ErrorKind::UnexpectedEof => {
                    let problem = "what kept the app open has ended".to_owned();
                    return Ok(Some(Err(problem)));
                }
                Err(error) => return Err(error),
            };
            match kind {
                PRINTED => {
                    output.write_all(&data)?;
                    output.flush()?;
                }
                LOGGED => errors.write_all(&data)?,
                DONE => {
                    // Until it can be asked again, or has ended.
                    let _ = stream.read(&mut [0]);
                    return Ok(Some(Ok(())));
                }
                _ => {
                    let problem = String::from_utf8_lossy(&data).into_owned();
                    return Ok(Some(Err(problem)));
                }
            }
        }
    }
}

/// Names of abstract sockets can be used by anyone.
fn is_own(stream: &UnixStream) -> bool {
    socket_peercred(stream).is_ok_and(|other| other.uid == getuid())
}

/// What's asked of the process that has the app.
#[derive(Debug, PartialEq)]
pub enum Request {
    /// To do what a script says.
    Run { script: String, timeout: Duration },
    /// To make room for another app, which it only does if its own has ended.
    Replace,
    /// To close the app, and end.
    Stop,
}

impl Request {
    fn write(&self, to: &mut impl Write) -> io::Result<()> {
        match self {
            Self::Run { script, timeout } => {
                write!(to, "run {}\n{script}", timeout.as_millis())
            }
            Self::Replace => to.write_all(b"replace\n"),
            Self::Stop => to.write_all(b"stop\n"),
        }
    }

    fn read(from: impl Read) -> Option<Self> {
        let mut from = BufReader::new(from);
        let mut line = String::new();
        from.read_line(&mut line).ok()?;
        match line.trim_end() {
            "replace" => Some(Self::Replace),
            "stop" => Some(Self::Stop),
            line => {
                let timeout = line.strip_prefix("run ")?.parse().ok()?;
                let mut script = String::new();
                from.read_to_string(&mut script).ok()?;
                Some(Self::Run {
                    script,
                    timeout: Duration::from_millis(timeout),
                })
            }
        }
    }
}

/// What the answer is made of: what the script and the app print, and what came of it.
const PRINTED: u8 = b'p';
const LOGGED: u8 = b'l';
const DONE: u8 = b'd';
const FAILED: u8 = b'f';

fn write_message(to: &mut impl Write, kind: u8, data: &[u8]) -> io::Result<()> {
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    to.write_all(&[kind])?;
    to.write_all(&length.to_le_bytes())?;
    to.write_all(data)
}

fn read_message(from: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut kind = [0];
    from.read_exact(&mut kind)?;
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let mut data = vec![0; u32::from_le_bytes(length) as usize];
    from.read_exact(&mut data)?;
    Ok((kind[0], data))
}

/// Goes to who asked last, until they have their answer.
#[derive(Clone, Default)]
struct Output(Arc<Mutex<Reader>>);

#[derive(Default)]
struct Reader {
    stream: Option<UnixStream>,
    /// What the app printed while there was nobody.
    kept: Vec<u8>,
}

impl Output {
    fn lock(&self) -> MutexGuard<'_, Reader> {
        self.0.lock().unwrap()
    }

    fn start(&self, stream: UnixStream) {
        let mut reader = self.lock();
        reader.stream = Some(stream);
        let kept = std::mem::take(&mut reader.kept);
        reader.send(LOGGED, &kept);
    }

    fn finish(&self, result: Result<(), String>) {
        self.finish_last(result);
        self.lock().stream = None;
    }

    /// The same, but whoever asked waits until the process has ended.
    fn finish_last(&self, result: Result<(), String>) {
        let mut reader = self.lock();
        match result {
            Ok(()) => reader.send(DONE, &[]),
            Err(problem) => reader.send(FAILED, problem.as_bytes()),
        };
    }

    /// Passes on what the app prints, until it has ended.
    fn follow(self, mut printed: PipeReader) {
        let mut data = [0; 4096];
        while let Ok(count @ 1..) = printed.read(&mut data) {
            let mut reader = self.lock();
            if !reader.send(LOGGED, &data[..count]) {
                reader.kept.extend(&data[..count]);
                let excess = reader.kept.len().saturating_sub(KEPT);
                reader.kept.drain(..excess);
            }
        }
    }
}

impl Reader {
    /// Returns whether it was sent. Those who don't take it are given up.
    fn send(&mut self, kind: u8, data: &[u8]) -> bool {
        let is_sent = self
            .stream
            .as_mut()
            .is_some_and(|stream| write_message(stream, kind, data).is_ok());
        if !is_sent {
            self.stream = None;
        }
        is_sent
    }
}

/// For what scripts print. It fails once who asked is gone, which ends the script.
impl Write for Output {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.lock().send(PRINTED, data) {
            Ok(data.len())
        } else {
            Err(ErrorKind::BrokenPipe.into())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        let reader = self.lock();
        let is_gone = reader.stream.as_ref().is_none_or(|stream| {
            let mut fds = [PollFd::new(stream, PollFlags::empty())];
            let _ = poll(&mut fds, Some(&Timespec::default()));
            fds[0].revents().contains(PollFlags::HUP)
        });
        if is_gone {
            Err(ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }
}

/// Waits for someone to ask for something.
fn accept(listener: &UnixListener) -> io::Result<Option<(Request, UnixStream)>> {
    let (stream, _) = listener.accept()?;
    if !is_own(&stream) {
        return Ok(None);
    }
    stream.set_read_timeout(Some(WRITE_TIME))?;
    stream.set_write_timeout(Some(WRITE_TIME))?;
    let request = Request::read(&stream);
    Ok(request.map(|request| (request, stream)))
}

/// Opens an app for the first who asks, and keeps it open for others, until it's told to stop
/// or nobody asks for `idle`. If the app ends before, the next who asks is told.
pub fn keep_open(
    listener: &UnixListener,
    mut command: Command,
    options: &Options,
    idle: Duration,
) -> io::Result<()> {
    let output = Output::default();
    let Some((mut request, stream)) = accept(listener)? else {
        return Ok(());
    };
    output.start(stream);
    let (printed, printer) = io::pipe()?;
    command.stdout(printer.try_clone()?).stderr(printer);
    let follower = output.clone();
    thread::spawn(move || follower.follow(printed));
    let mut app = match open(command, options) {
        Ok(app) => app,
        Err(problem) => {
            output.finish(Err(problem));
            return Ok(());
        }
    };
    loop {
        let ended = app.ended();
        match request {
            Request::Stop => {
                let result = if ended.is_some() {
                    Ok(())
                } else {
                    close(&mut app)
                };
                output.finish_last(result);
                return Ok(());
            }
            Request::Replace if ended.is_some() => {
                output.finish_last(Ok(()));
                return Ok(());
            }
            Request::Replace => {
                let problem = "the app is already open: `thinpane drive stop` closes it";
                output.finish(Err(problem.to_owned()));
            }
            Request::Run { script, timeout } => {
                if let Some(status) = ended {
                    output.finish(Err(format!(
                        "the app has ended since the last script: {status}\n\
                         `thinpane drive start` opens it again"
                    )));
                    return Ok(());
                }
                let result = Script::parse(&script)
                    .and_then(|script| script.run(&mut app, timeout, &mut output.clone()));
                output.finish(result);
            }
        }
        let deadline = Instant::now() + idle;
        request = loop {
            if !app.rest(listener, deadline) {
                // Nobody is there to be told if it doesn't end well.
                let _ = close(&mut app);
                return Ok(());
            }
            // Others can't stop it by asking for nonsense.
            if let Ok(Some((request, stream))) = accept(listener) {
                output.start(stream);
                break request;
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_arrive_as_they_were() {
        for request in [
            Request::Run {
                script: "click \"One\"\n\nelements".to_owned(),
                timeout: Duration::from_millis(1500),
            },
            Request::Replace,
            Request::Stop,
        ] {
            let mut sent = Vec::new();
            request.write(&mut sent).unwrap();
            assert_eq!(Request::read(&sent[..]), Some(request));
        }
        assert_eq!(Request::read(&b"jump\n"[..]), None);
    }

    #[test]
    fn keeps_only_the_last_of_what_is_printed() {
        let (printed, mut printer) = io::pipe().unwrap();
        let output = Output::default();
        let follower = output.clone();
        let thread = thread::spawn(move || follower.follow(printed));
        printer.write_all(&vec![b'a'; KEPT]).unwrap();
        printer.write_all(b"the end").unwrap();
        drop(printer);
        thread.join().unwrap();
        let kept = &output.lock().kept;
        assert_eq!(kept.len(), KEPT);
        assert!(kept.ends_with(b"athe end"));
    }
}
