//! The app's side of the clipboard, on the thread with its windows.

use std::sync::{
    OnceLock,
    mpsc::{Sender, channel},
};

use super::{Content, Format};
use crate::Error;

type Server = Box<dyn Fn(Request) + Send + Sync>;

static SERVER: OnceLock<Server> = OnceLock::new();

pub(super) fn ask<T: Send + 'static>(
    request: impl FnOnce(Answer<T>) -> Request,
) -> Result<T, Error> {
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

/// What modules want done with the clipboard.
pub enum Request {
    Write(Content, Answer<()>),
    Read(Format, Answer<Content>),
    Formats(Answer<Vec<Format>>),
}

/// To be called before the app makes modules. The function is called on any thread.
pub fn serve(server: impl Fn(Request) + Send + Sync + 'static) {
    SERVER.get_or_init(|| Box::new(server));
}
