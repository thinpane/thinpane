//! What's copied and pasted, also between apps.

use std::{
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

use winit::{
    data_transfer::{DataTransferSendBuilder, TypeHint, TypedData},
    error::{FetchError, TransferError},
    event_loop::{ActiveEventLoop, AsyncRequestSerial},
};

/// How long another app has to say what it copied.
const READ_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Board {
    /// For what's copied with keys.
    Clipboard,
    /// What's selected, which the middle mouse button pastes. Only Linux has it.
    Selection,
}

pub enum Request {
    Write(Board, String),
    Read(Board, Done),
}

/// Gets the text that was read, which is empty if there's none.
pub type Done = Box<dyn FnOnce(String) + Send>;

#[derive(Default)]
pub struct Clipboard {
    /// What the app wrote last on each board, until another app writes there.
    written: [Weak<String>; 2],
    reads: Vec<Read>,
}

/// A text that another app was asked for.
struct Read {
    serial: AsyncRequestSerial,
    done: Done,
    deadline: Instant,
}

impl Clipboard {
    pub fn handle(&mut self, event_loop: &dyn ActiveEventLoop, request: Request) {
        match request {
            Request::Write(board, text) => {
                if let Err(error) = self.write(event_loop, board, text) {
                    eprintln!("warning: failed to copy: {error}");
                }
            }
            Request::Read(board, done) => self.read(event_loop, board, done),
        }
    }

    fn write(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        board: Board,
        text: String,
    ) -> Result<(), TransferError> {
        let text = Arc::new(text);
        self.written[board as usize] = Arc::downgrade(&text);
        // It's dropped once another app writes something.
        let data = DataTransferSendBuilder::new(text)
            .with_type(TypeHint::Plaintext, |text, _| Some(String::clone(text)))
            .build();
        match board {
            Board::Clipboard => event_loop.set_clipboard(data),
            Board::Selection => match event_loop.primary_selection_ext() {
                Some(selection) => selection.set_primary_selection(data),
                None => Ok(()),
            },
        }
    }

    fn read(&mut self, event_loop: &dyn ActiveEventLoop, board: Board, done: Done) {
        // Wayland gives what was there before until it has passed on what was written.
        if cfg!(target_os = "linux")
            && let Some(text) = self.written[board as usize].upgrade()
        {
            done(String::clone(&text));
            return;
        }
        match ask(event_loop, board) {
            Ok(Some(serial)) => self.reads.push(Read {
                serial,
                done,
                deadline: Instant::now() + READ_TIMEOUT,
            }),
            // There's nothing, or something else than text.
            Ok(None) | Err(FetchError::TransferType) => done(String::new()),
            Err(error) => {
                eprintln!("warning: failed to paste: {error}");
                done(String::new());
            }
        }
    }

    /// Takes what the event loop got from another app.
    pub fn receive(&mut self, serial: AsyncRequestSerial, data: &dyn TypedData) {
        // It may be too late.
        let Some(index) = self.reads.iter().position(|read| read.serial == serial) else {
            return;
        };
        let text = data.try_as_string().unwrap_or_else(|error| {
            eprintln!("warning: failed to paste: {error}");
            String::new()
        });
        (self.reads.swap_remove(index).done)(text);
    }

    /// Gives up on apps that don't answer, and returns when it has to be called again.
    pub fn check_time(&mut self) -> Option<Instant> {
        let now = Instant::now();
        for read in self.reads.extract_if(.., |read| read.deadline <= now) {
            eprintln!("warning: failed to paste: the app that copied doesn't answer");
            (read.done)(String::new());
        }
        self.reads.iter().map(|read| read.deadline).min()
    }
}

/// Asks for the text on a board, if there's something.
fn ask(
    event_loop: &dyn ActiveEventLoop,
    board: Board,
) -> Result<Option<AsyncRequestSerial>, FetchError> {
    let id = match board {
        Board::Clipboard => event_loop.clipboard(),
        Board::Selection => event_loop
            .primary_selection_ext()
            .map_or(Ok(None), |selection| selection.primary_selection()),
    };
    let id = id.map_err(|error| match error {
        TransferError::Os(error) => FetchError::Os(error),
        // Without a clipboard, there's nothing to paste.
        _ => FetchError::TransferType,
    })?;
    id.map(|id| event_loop.fetch_data_transfer(id, &TypeHint::Plaintext))
        .transpose()
}
