//! What's copied and pasted between apps.
//!
//! These functions wait for the thread with the app's windows, so only tasks can call them. Other
//! apps can take seconds to say what they copied.

use std::sync::{
    OnceLock,
    mpsc::{Sender, channel},
};

use bytes::Bytes;

use crate::Error;

type Server = Box<dyn Fn(Request) + Send + Sync>;

static SERVER: OnceLock<Server> = OnceLock::new();

/// Something that's copied, in all the formats that other apps can choose from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    pub text: Option<String>,
    pub html: Option<String>,
    /// A file with an image. Only write PNGs, which all apps know, but other apps may have copied
    /// other kinds.
    pub image: Option<Bytes>,
    /// The addresses of files and folders, which start with `file://`. Other apps may have copied
    /// other addresses too.
    pub files: Vec<String>,
}

impl Content {
    pub fn formats(&self) -> Vec<Format> {
        [
            self.text.is_some().then_some(Format::Text),
            self.html.is_some().then_some(Format::Html),
            self.image.is_some().then_some(Format::Image),
            (!self.files.is_empty()).then_some(Format::Files),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What it is in only this format.
    pub fn only(&self, format: Format) -> Self {
        let mut content = Self::default();
        match format {
            Format::Text => content.text.clone_from(&self.text),
            Format::Html => content.html.clone_from(&self.html),
            Format::Image => content.image.clone_from(&self.image),
            Format::Files => content.files.clone_from(&self.files),
        }
        content
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Html,
    Image,
    Files,
}

/// Replaces what was copied before.
pub fn write(content: Content) -> Result<(), Error> {
    ask(|answer| Request::Write(content, answer))
}

/// Returns what was copied, only in this format. There's nothing in it if it isn't there like that.
pub fn read(format: Format) -> Result<Content, Error> {
    ask(|answer| Request::Read(format, answer))
}

/// Returns the formats of what was copied, without reading it.
pub fn formats() -> Result<Vec<Format>, Error> {
    ask(Request::Formats)
}

fn ask<T: Send + 'static>(request: impl FnOnce(Answer<T>) -> Request) -> Result<T, Error> {
    let server = SERVER.get().ok_or("no app runs")?;
    let (sender, answer) = channel();
    server(request(answer_to(sender)));
    // It's never answered if the app ends before that.
    answer.recv().map_err(|_| "the app has ended")?
}

fn answer_to<T: Send + 'static>(sender: Sender<Result<T, Error>>) -> Answer<T> {
    Box::new(move |result| {
        let _ = sender.send(result);
    })
}

/// Gets what was asked for.
pub type Answer<T> = Box<dyn FnOnce(Result<T, Error>) + Send>;

/// What modules want done with the clipboard. Only for who runs the app.
pub enum Request {
    Write(Content, Answer<()>),
    Read(Format, Answer<Content>),
    Formats(Answer<Vec<Format>>),
}

/// Only for who runs the app, before it makes modules. The function is called on any thread.
pub fn serve(server: impl Fn(Request) + Send + Sync + 'static) {
    SERVER.get_or_init(|| Box::new(server));
}
