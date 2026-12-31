//! Keeps an app open between scripts of `thinpane drive`. A process in the background has the
//! app and its invisible window, and others send it what to do, one after another.

use std::{
    env,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::Shutdown,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener, UnixStream},
    },
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    net::sockopt::socket_peercred,
    process::getuid,
};

use crate::drive::{OpenApp, Options, Script};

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

    /// Asks for something, and passes on what's printed meanwhile and notes about the app.
    /// Returns nothing if no app is open, or else what came of it.
    pub fn ask(
        &self,
        request: &Request,
        output: &mut impl Write,
        notes: &mut impl Write,
    ) -> io::Result<Option<Result<(), String>>> {
        let mut stream = match UnixStream::connect_addr(&self.0) {
            Ok(stream) => stream,
            Err(error) if error.kind() == ErrorKind::ConnectionRefused => return Ok(None),
            Err(error) => return Err(error),
        };
        if !is_own(&stream) {
            return Err(io::Error::other("another user has it"));
        }
        let sent = request.write(&mut stream);
        match sent.and_then(|()| stream.shutdown(Shutdown::Write)) {
            // It ended before it took the request.
            Err(error) if error.kind() == ErrorKind::BrokenPipe => return Ok(None),
            sent => sent?,
        }
        loop {
            let (kind, data) = match read_message(&mut stream) {
                Ok(message) => message,
                Err(error) if error.kind() == ErrorKind::UnexpectedEof => {
                    let problem = "what kept the app open has ended".to_owned();
                    return Ok(Some(Err(problem)));
                }
                // It ended before it took the request.
                Err(error) if error.kind() == ErrorKind::ConnectionReset => return Ok(None),
                Err(error) => return Err(error),
            };
            match kind {
                PRINTED => {
                    output.write_all(&data)?;
                    output.flush()?;
                }
                NOTED => notes.write_all(&data)?,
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

/// What the answer is made of: what the script prints, notes about the app, and what came of it.
const PRINTED: u8 = b'p';
const NOTED: u8 = b'n';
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

/// Goes to who asked. It fails once they're gone, which ends the script.
struct Output<'a> {
    stream: &'a UnixStream,
    kind: u8,
}

impl Write for Output<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        write_message(&mut self.stream, self.kind, data)?;
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut fds = [PollFd::new(self.stream, PollFlags::empty())];
        poll(&mut fds, Some(&Timespec::default()))?;
        if fds[0].revents().contains(PollFlags::HUP) {
            Err(ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }
}

/// The last part of an answer. Whoever asked may be gone.
fn finish(mut stream: &UnixStream, result: Result<(), String>) {
    let _ = match result {
        Ok(()) => write_message(&mut stream, DONE, &[]),
        Err(problem) => write_message(&mut stream, FAILED, problem.as_bytes()),
    };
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
/// or nobody asks for `idle`. If the app ends before, the next who asks is told. Returns the
/// last who asked, who waits until the process has ended.
pub fn keep_open(
    listener: &UnixListener,
    command: Command,
    options: &Options,
    idle: Duration,
) -> io::Result<Option<UnixStream>> {
    let Some((mut request, mut stream)) = accept(listener)? else {
        return Ok(None);
    };
    let mut app = match OpenApp::new(command, options) {
        Ok(app) => app,
        Err(problem) => {
            finish(&stream, Err(problem));
            return Ok(Some(stream));
        }
    };
    loop {
        let ended = app.app.ended();
        let (result, is_last) = match (request, ended) {
            (Request::Stop, None) => (app.close(), true),
            (Request::Stop | Request::Replace, Some(_)) => (Ok(()), true),
            (Request::Replace, None) => {
                let problem = "the app is already open: `thinpane drive stop` closes it";
                (Err(problem.to_owned()), false)
            }
            (Request::Run { .. }, Some(status)) => {
                let problem = format!(
                    "the app has ended since the last script: {status}\n\
                     `thinpane drive start` opens it again."
                );
                (Err(app.with_log(&problem)), true)
            }
            (Request::Run { script, timeout }, None) => {
                let output = |kind| Output {
                    stream: &stream,
                    kind,
                };
                let result = Script::parse(&script).and_then(|script| {
                    app.run(script, timeout, &mut output(PRINTED), &mut output(NOTED))
                });
                (result, false)
            }
        };
        finish(&stream, result);
        if is_last {
            return Ok(Some(stream));
        }
        // They wait until it can be asked again.
        drop(stream);
        let deadline = Instant::now() + idle;
        (request, stream) = loop {
            if !app.app.rest(listener, deadline) {
                // Nobody is there to be told if it doesn't end well.
                let _ = app.close();
                return Ok(None);
            }
            // Others can't stop it by asking for nonsense.
            if let Ok(Some(asked)) = accept(listener) {
                break asked;
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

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
    fn nothing_is_open_if_it_ends_when_asked() {
        let address = Address::new(Path::new("/nothing_is_open_if_it_ends_when_asked"));
        let listener = address.listen().unwrap().unwrap();
        let asking =
            thread::spawn(move || address.ask(&Request::Stop, &mut io::sink(), &mut io::sink()));
        poll(&mut [PollFd::new(&listener, PollFlags::IN)], None).unwrap();
        // Usually it has asked by then, and waits for the answer.
        thread::sleep(Duration::from_millis(100));
        drop(listener);
        assert_eq!(asking.join().unwrap().unwrap(), None);
    }
}
