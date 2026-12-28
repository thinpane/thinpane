//! What's copied and pasted, also between apps.

use std::{
    convert::Infallible,
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::Duration,
};

use winit::event_loop::OwnedDisplayHandle;

#[cfg(target_os = "linux")]
use linux::serve;
#[cfg(not(target_os = "linux"))]
use others::serve;

/// How long closing the app waits for the last changes to be done.
const EXIT_TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Board {
    /// For what's copied with keys.
    Clipboard,
    /// What's selected, which the middle mouse button pastes. Only Linux has it.
    Selection,
}

/// Uses a thread of its own, because other apps can take long to say what they copied.
pub struct Clipboard {
    /// Always there until it's dropped.
    requests: Option<Sender<Request>>,
    /// Fails once the thread ended.
    end: Receiver<Infallible>,
}

enum Request {
    Write(Board, String),
    Read(Board, Box<dyn FnOnce(String) + Send>),
}

impl Clipboard {
    pub fn new(display: OwnedDisplayHandle) -> Self {
        let (requests, received) = channel();
        let (ended, end) = channel();
        thread::spawn(move || {
            serve(display, &received);
            drop(ended);
        });
        Self {
            requests: Some(requests),
            end,
        }
    }

    pub fn write(&self, board: Board, text: String) {
        self.send(Request::Write(board, text));
    }

    /// Calls `done` on another thread, with an empty text if there's none.
    pub fn read(&self, board: Board, done: impl FnOnce(String) + Send + 'static) {
        self.send(Request::Read(board, Box::new(done)));
    }

    fn send(&self, request: Request) {
        if let Some(requests) = &self.requests {
            let _ = requests.send(request);
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        self.requests = None;
        let _ = self.end.recv_timeout(EXIT_TIMEOUT);
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        sync::mpsc::{Receiver, channel},
        thread,
        time::{Duration, Instant},
    };

    use winit::{
        event_loop::OwnedDisplayHandle,
        raw_window_handle::{HasDisplayHandle, RawDisplayHandle},
    };
    use zbus::{blocking::connection::Builder, zvariant::OwnedValue};

    use super::{Board, Request};

    const SETTINGS_TIMEOUT: Duration = Duration::from_millis(500);

    /// How long another app has to say what it copied.
    const READ_TIMEOUT: Duration = Duration::from_secs(3);

    /// After this long, it may never answer.
    const SLOW_READ_TIME: Duration = Duration::from_millis(200);

    /// How long the desktop gets to pass on what was written. Until it has, which it
    /// doesn't say, reading gives what was there before.
    const WRITE_TIME: Duration = Duration::from_millis(50);

    struct Clipboard {
        clipboard: smithay_clipboard::Clipboard,
        last_write: Option<Instant>,
        /// Has to be dropped after the clipboard that uses it.
        display: OwnedDisplayHandle,
    }

    pub fn serve(display: OwnedDisplayHandle, requests: &Receiver<Request>) {
        let mut clipboard = Clipboard::new(display);
        for request in requests {
            match request {
                Request::Write(board, text) => clipboard.write(board, text),
                Request::Read(Board::Selection, done) if !pastes_selection() => {
                    done(String::new());
                }
                Request::Read(board, done) => {
                    let text;
                    (clipboard, text) = clipboard.read(board);
                    done(text);
                }
            }
        }
    }

    impl Clipboard {
        fn new(display: OwnedDisplayHandle) -> Self {
            let Ok(RawDisplayHandle::Wayland(handle)) =
                display.display_handle().map(|handle| handle.as_raw())
            else {
                unreachable!("Linux apps only run on Wayland");
            };
            // SAFETY: the display is kept until the clipboard is gone.
            let clipboard = unsafe { smithay_clipboard::Clipboard::new(handle.display.as_ptr()) };
            Self {
                clipboard,
                last_write: None,
                display,
            }
        }

        fn write(&mut self, board: Board, text: String) {
            match board {
                Board::Clipboard => self.clipboard.store(text),
                Board::Selection => self.clipboard.store_primary(text),
            }
            self.last_write = Some(Instant::now());
        }

        /// Gives up after some time, since the other app may never answer.
        fn read(self, board: Board) -> (Self, String) {
            if let Some(time) = self.last_write {
                thread::sleep(WRITE_TIME.saturating_sub(time.elapsed()));
            }
            let display = self.display.clone();
            let (sender, receiver) = channel();
            thread::spawn(move || {
                let text = match board {
                    Board::Clipboard => self.clipboard.load(),
                    Board::Selection => self.clipboard.load_primary(),
                };
                // It fails too if there's something else than text.
                let _ = sender.send((self, text.unwrap_or_default()));
            });
            if let Ok(answer) = receiver.recv_timeout(SLOW_READ_TIME) {
                return answer;
            }
            // One that waits can't do anything else. The next can only copy once it has
            // heard of the keyboard, so it can't be made as late as when it's needed.
            let next = Self::new(display);
            receiver.recv_timeout(READ_TIMEOUT).unwrap_or_else(|_| {
                eprintln!("warning: failed to paste: the app that copied doesn't answer");
                (next, String::new())
            })
        }
    }

    /// Whether the middle mouse button pastes. GNOME has a setting for it, and other
    /// desktops always do.
    fn pastes_selection() -> bool {
        let read = || -> zbus::Result<bool> {
            let bus = Builder::session()?
                .method_timeout(SETTINGS_TIMEOUT)
                .build()?;
            let reply = bus.call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                "ReadOne",
                &("org.gnome.desktop.interface", "gtk-enable-primary-paste"),
            )?;
            let value: OwnedValue = reply.body().deserialize()?;
            Ok(bool::try_from(value)?)
        };
        read().unwrap_or(true)
    }
}

#[cfg(not(target_os = "linux"))]
mod others {
    use std::sync::mpsc::Receiver;

    use winit::event_loop::OwnedDisplayHandle;

    use super::{Board, Request};

    pub fn serve(_: OwnedDisplayHandle, requests: &Receiver<Request>) {
        let mut clipboard = match arboard::Clipboard::new() {
            Ok(clipboard) => clipboard,
            Err(error) => {
                eprintln!("warning: failed to open the clipboard: {error}");
                // Whoever waits for a text has to get an answer.
                for request in requests {
                    if let Request::Read(_, done) = request {
                        done(String::new());
                    }
                }
                return;
            }
        };
        for request in requests {
            match request {
                // Only Linux has it.
                Request::Write(Board::Selection, _) => {}
                Request::Read(Board::Selection, done) => done(String::new()),
                Request::Write(Board::Clipboard, text) => {
                    if let Err(error) = clipboard.set_text(text) {
                        eprintln!("warning: failed to copy: {error}");
                    }
                }
                // It also fails if there's something else than text.
                Request::Read(Board::Clipboard, done) => {
                    done(clipboard.get_text().unwrap_or_default())
                }
            }
        }
    }
}
