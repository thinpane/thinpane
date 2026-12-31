//! What's copied and pasted, also between apps.

use std::{
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

use native::{
    Error,
    clipboard::{Answer, Content, Format},
};
use winit::{
    data_transfer::{DataTransferId, DataTransferSendBuilder, TypeHint, TypedData},
    error::{FetchError, TransferError},
    event_loop::{ActiveEventLoop, AsyncRequestSerial},
};

/// How long another app has to say what it copied.
const READ_TIMEOUT: Duration = Duration::from_secs(3);

/// Other apps may take HTML for something else than UTF-8 without it. Browsers do this too.
const CHARSET: &str = "<meta charset='utf-8'>";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Board {
    /// For what's copied with keys.
    Clipboard,
    /// What's selected, which the middle mouse button pastes. Only Linux has it.
    Selection,
}

pub enum Request {
    Write(Board, Content, Answer<()>),
    Read(Board, Format, Answer<Option<String>>),
    /// Asks for the formats of what's on the clipboard.
    Formats(Answer<Vec<Format>>),
}

impl Request {
    pub fn copy(board: Board, text: String) -> Self {
        let content = Content {
            text: Some(text),
            html: None,
        };
        Self::Write(
            board,
            content,
            Box::new(|result| {
                if let Err(error) = result {
                    eprintln!("warning: failed to copy: {error}");
                }
            }),
        )
    }

    /// The text that `done` gets is empty if there's none.
    pub fn paste(board: Board, done: impl FnOnce(String) + Send + 'static) -> Self {
        Self::Read(
            board,
            Format::Text,
            Box::new(|result| {
                let text = result.unwrap_or_else(|error| {
                    eprintln!("warning: failed to paste: {error}");
                    None
                });
                done(text.unwrap_or_default());
            }),
        )
    }
}

impl From<native::clipboard::Request> for Request {
    fn from(request: native::clipboard::Request) -> Self {
        use native::clipboard::Request;

        match request {
            Request::Write(content, answer) => Self::Write(Board::Clipboard, content, answer),
            Request::Read(format, answer) => Self::Read(Board::Clipboard, format, answer),
            Request::Formats(answer) => Self::Formats(answer),
        }
    }
}

#[derive(Default)]
pub struct Clipboard {
    /// What the app wrote last on each board, until another app writes there.
    written: [Weak<Content>; 2],
    reads: Vec<Read>,
}

/// Something that another app was asked for.
struct Read {
    serial: AsyncRequestSerial,
    format: Format,
    answer: Answer<Option<String>>,
    deadline: Instant,
}

impl Clipboard {
    pub fn handle(&mut self, event_loop: &dyn ActiveEventLoop, request: Request) {
        match request {
            Request::Write(board, content, answer) => {
                answer(self.write(event_loop, board, content).map_err(Error::from));
            }
            Request::Read(board, format, answer) => self.read(event_loop, board, format, answer),
            Request::Formats(answer) => answer(self.formats(event_loop)),
        }
    }

    fn write(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        board: Board,
        content: Content,
    ) -> Result<(), TransferError> {
        let content = Arc::new(content);
        self.written[board as usize] = Arc::downgrade(&content);
        let formats = formats_of(&content);
        // It's dropped once another app writes something.
        let mut data = DataTransferSendBuilder::new(content);
        for format in formats {
            data.add_type(hint(format), move |content, _| match format {
                Format::Text => content.text.clone(),
                Format::Html => content.html.as_ref().map(|html| format!("{CHARSET}{html}")),
            });
        }
        let data = data.build();
        match board {
            Board::Clipboard => event_loop.set_clipboard(data),
            Board::Selection => match event_loop.primary_selection_ext() {
                Some(selection) => selection.set_primary_selection(data),
                None => Ok(()),
            },
        }
    }

    /// What's still there of what the app wrote, on Wayland. That gives what was there before
    /// until it has passed on what was written.
    fn own(&self, board: Board) -> Option<Arc<Content>> {
        self.written[board as usize]
            .upgrade()
            .filter(|_| cfg!(target_os = "linux"))
    }

    fn read(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        board: Board,
        format: Format,
        answer: Answer<Option<String>>,
    ) {
        if let Some(content) = self.own(board) {
            answer(Ok(match format {
                Format::Text => content.text.clone(),
                Format::Html => content.html.clone(),
            }));
            return;
        }
        match ask(event_loop, board, format) {
            Ok(Some(serial)) => self.reads.push(Read {
                serial,
                format,
                answer,
                deadline: Instant::now() + READ_TIMEOUT,
            }),
            Ok(None) => answer(Ok(None)),
            Err(error) => answer(Err(error)),
        }
    }

    fn formats(&self, event_loop: &dyn ActiveEventLoop) -> Result<Vec<Format>, Error> {
        if let Some(content) = self.own(Board::Clipboard) {
            return Ok(formats_of(&content));
        }
        let Some(id) = find(event_loop, Board::Clipboard)? else {
            return Ok(Vec::new());
        };
        let data = event_loop.data_transfer(id)?;
        Ok([Format::Text, Format::Html]
            .into_iter()
            .filter(|format| data.has_type(&hint(*format)))
            .collect())
    }

    /// Takes what the event loop got from another app.
    pub fn receive(&mut self, serial: AsyncRequestSerial, data: &dyn TypedData) {
        // It may be too late.
        let Some(index) = self.reads.iter().position(|read| read.serial == serial) else {
            return;
        };
        let read = self.reads.swap_remove(index);
        let text = data.try_as_string().map(|text| match read.format {
            Format::Text => text,
            Format::Html => match text.strip_prefix(CHARSET) {
                Some(html) => html.to_owned(),
                None => text,
            },
        });
        (read.answer)(text.map(Some).map_err(Error::from));
    }

    /// Gives up on apps that don't answer, and returns when it has to be called again.
    pub fn check_time(&mut self) -> Option<Instant> {
        let now = Instant::now();
        for read in self.reads.extract_if(.., |read| read.deadline <= now) {
            (read.answer)(Err("the app that copied doesn't answer".into()));
        }
        self.reads.iter().map(|read| read.deadline).min()
    }
}

/// Asks for what's on a board, if it's there in this format.
fn ask(
    event_loop: &dyn ActiveEventLoop,
    board: Board,
    format: Format,
) -> Result<Option<AsyncRequestSerial>, Error> {
    let Some(id) = find(event_loop, board)? else {
        return Ok(None);
    };
    match event_loop.fetch_data_transfer(id, &hint(format)) {
        Ok(serial) => Ok(Some(serial)),
        Err(FetchError::TransferType) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Returns what's on a board, if there's something.
fn find(
    event_loop: &dyn ActiveEventLoop,
    board: Board,
) -> Result<Option<DataTransferId>, TransferError> {
    match board {
        Board::Clipboard => event_loop.clipboard(),
        Board::Selection => match event_loop.primary_selection_ext() {
            Some(selection) => selection.primary_selection(),
            None => Ok(None),
        },
    }
}

fn hint(format: Format) -> TypeHint {
    match format {
        Format::Text => TypeHint::Plaintext,
        Format::Html => TypeHint::Html,
    }
}

fn formats_of(content: &Content) -> Vec<Format> {
    let text = content.text.is_some().then_some(Format::Text);
    let html = content.html.is_some().then_some(Format::Html);
    text.into_iter().chain(html).collect()
}
