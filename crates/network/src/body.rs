use std::{
    collections::VecDeque,
    io,
    ops::Range,
    path::PathBuf,
    pin::Pin,
    task::{Context, Poll, ready},
};

use bytes::Bytes;
use http_body::{Frame, SizeHint};
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncSeekExt, ReadBuf, SeekFrom},
    sync::watch,
};

use crate::Error;

/// How much is sent at once. No more than this of a file is read ahead.
const CHUNK: usize = 64 * 1024;

/// What a request sends, one part after another.
#[derive(Debug, Clone, Default)]
pub struct Body(Vec<Part>);

#[derive(Debug, Clone)]
enum Part {
    Bytes(Bytes),
    /// All of it if there's no range.
    File(PathBuf, Option<Range<u64>>),
}

impl Body {
    pub fn push(&mut self, bytes: impl Into<Bytes>) {
        self.0.push(Part::Bytes(bytes.into()));
    }

    /// Adds a file, which is read while it's sent.
    pub fn push_file(&mut self, path: impl Into<PathBuf>) {
        self.0.push(Part::File(path.into(), None));
    }

    /// Adds some of a file's bytes, which are read while they're sent.
    pub fn push_part_of_file(&mut self, path: impl Into<PathBuf>, range: Range<u64>) {
        self.0.push(Part::File(path.into(), Some(range)));
    }

    /// Opens the files, to know how much there is to send.
    pub(crate) async fn open(&self) -> Result<OpenBody, Error> {
        let mut parts = VecDeque::new();
        let mut left = 0;
        for part in &self.0 {
            let part = match part {
                Part::Bytes(bytes) => {
                    left += bytes.len() as u64;
                    OpenPart::Bytes(bytes.clone())
                }
                Part::File(path, range) => {
                    let file = OpenFile::open(path.clone(), range.clone())
                        .await
                        .map_err(|error| Error::Other(error.to_string()))?;
                    left += file.left;
                    OpenPart::File(file)
                }
            };
            parts.push_back(part);
        }
        Ok(OpenBody {
            parts,
            left,
            sent: watch::Sender::new(0),
        })
    }
}

impl<T: Into<Bytes>> From<T> for Body {
    fn from(bytes: T) -> Self {
        Self(vec![Part::Bytes(bytes.into())])
    }
}

pub(crate) struct OpenBody {
    parts: VecDeque<OpenPart>,
    /// How many bytes there are still to send.
    left: u64,
    sent: watch::Sender<u64>,
}

enum OpenPart {
    Bytes(Bytes),
    File(OpenFile),
}

struct OpenFile {
    path: PathBuf,
    file: File,
    /// The server was told how long the file is, so what's added later isn't sent.
    left: u64,
    buffer: Box<[u8]>,
}

impl OpenBody {
    pub fn is_empty(&self) -> bool {
        self.left == 0
    }

    pub fn len(&self) -> u64 {
        self.left
    }

    /// How many bytes the connection has taken, while it takes them.
    pub fn sent(&self) -> watch::Receiver<u64> {
        self.sent.subscribe()
    }
}

impl OpenFile {
    async fn open(path: PathBuf, range: Option<Range<u64>>) -> io::Result<Self> {
        let opened = async {
            let mut file = File::open(&path).await?;
            let metadata = file.metadata().await?;
            if !metadata.is_file() {
                return Err(io::Error::other("it isn't a file"));
            }
            let Some(range) = range else {
                return Ok((file, metadata.len()));
            };
            if metadata.len() < range.end {
                return Err(io::Error::other("it became shorter"));
            }
            file.seek(SeekFrom::Start(range.start)).await?;
            Ok((file, range.end - range.start))
        };
        match opened.await {
            Ok((file, left)) => Ok(Self {
                path,
                file,
                left,
                buffer: vec![0; CHUNK].into(),
            }),
            Err(error) => Err(in_file(&path, &error)),
        }
    }

    /// Returns nothing at the end.
    fn poll_read(&mut self, context: &mut Context) -> Poll<io::Result<Bytes>> {
        if self.left == 0 {
            return Poll::Ready(Ok(Bytes::new()));
        }
        let length = self.left.min(CHUNK as u64) as usize;
        let mut buffer = ReadBuf::new(&mut self.buffer[..length]);
        if let Err(error) = ready!(Pin::new(&mut self.file).poll_read(context, &mut buffer)) {
            return Poll::Ready(Err(in_file(&self.path, &error)));
        }
        let read = buffer.filled();
        if read.is_empty() {
            let error = io::Error::other("it became shorter while it was sent");
            return Poll::Ready(Err(in_file(&self.path, &error)));
        }
        self.left -= read.len() as u64;
        Poll::Ready(Ok(Bytes::copy_from_slice(read)))
    }
}

fn in_file(path: &std::path::Path, error: &io::Error) -> io::Error {
    io::Error::other(format!("failed to read {}: {error}", path.display()))
}

impl http_body::Body for OpenBody {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context,
    ) -> Poll<Option<io::Result<Frame<Bytes>>>> {
        while let Some(part) = self.parts.front_mut() {
            let data = match part {
                OpenPart::Bytes(bytes) => bytes.split_to(bytes.len().min(CHUNK)),
                OpenPart::File(file) => ready!(file.poll_read(context))?,
            };
            if data.is_empty() {
                self.parts.pop_front();
                continue;
            }
            let length = data.len() as u64;
            self.left -= length;
            self.sent.send_modify(|sent| *sent += length);
            return Poll::Ready(Some(Ok(Frame::data(data))));
        }
        Poll::Ready(None)
    }

    fn is_end_stream(&self) -> bool {
        self.is_empty()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left)
    }
}
