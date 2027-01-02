//! A terminal, and the thread that processes its output.

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use parking_lot::{Mutex, MutexGuard};
use thinpane_native::{
    Bytes, Emitter, Error, Redraw,
    clipboard::{self, Content},
};

use crate::{
    ghostty::{self, Data, Drag, Effects, Link, Screen, Size},
    paint::Painter,
};

/// How much output is processed at a time. Keys and frames don't wait for more than that.
const CHUNK: usize = 16 * 1024;
/// How often the selection goes on by a row while the mouse is past the edge.
const SCROLL_INTERVAL: Duration = Duration::from_millis(15);
/// How long a program can keep the screen as it is.
pub const MAX_HOLD: Duration = Duration::from_secs(1);
/// For how long nothing has to happen before the history is made smaller, and then between each
/// part of it.
const IDLE: Duration = Duration::from_secs(2);
const COMPRESSION_INTERVAL: Duration = Duration::from_millis(5);

/// Columns and rows.
pub type Grid = (u16, u16);

/// The largest in each direction.
pub const MAX_CELLS: u16 = 2000;

/// What JavaScript hears of. Each has the terminal's id.
#[derive(Clone, Default)]
pub struct Events {
    /// Whether it's an answer comes last.
    pub data: Emitter<(u32, Bytes, bool)>,
    pub written: Emitter<u32>,
    /// The size that it has, and what fits the view, once it had one.
    pub resize: Emitter<(u32, Grid, Option<Grid>)>,
    pub title: Emitter<(u32, String)>,
    pub bell: Emitter<u32>,
    pub link: Emitter<(u32, String)>,
}

pub enum Work {
    Write {
        output: Bytes,
        /// It was processed before, so nothing of it is answered again.
        is_replay: bool,
    },
    SetMaxSize(Option<Grid>),
    Clear,
    Reset,
    /// The mouse selects past the edge.
    ScrollSelection,
}

/// All that JavaScript made and didn't close. They end with the app, or when it reloads.
#[derive(Clone)]
pub struct Terminals {
    by_id: Arc<Mutex<HashMap<u32, Arc<Terminal>>>>,
    last_id: Arc<AtomicU32>,
    events: Events,
}

impl Terminals {
    pub fn new(events: Events) -> Self {
        Self {
            by_id: Arc::default(),
            last_id: Arc::default(),
            events,
        }
    }

    pub fn create(&self, history: usize, can_copy: bool) -> Result<u32, Error> {
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        let terminal = Terminal::new(id, history, can_copy, self.events.clone())?;
        self.by_id.lock().insert(id, Arc::new(terminal));
        Ok(id)
    }

    pub fn get(&self, id: u32) -> Option<Arc<Terminal>> {
        self.by_id.lock().get(&id).cloned()
    }

    /// Does something with one, unless it's closed.
    pub fn with<T>(&self, id: u32, then: impl FnOnce(&Terminal) -> T) -> Option<T> {
        self.get(id).map(|terminal| then(&terminal))
    }

    pub fn send(&self, id: u32, work: Work) {
        self.with(id, |terminal| terminal.send(work));
    }

    pub fn close(&self, id: u32) {
        self.by_id.lock().remove(&id);
    }
}

/// Its thread ends with it.
pub struct Terminal {
    pub shared: Arc<Shared>,
    sender: Sender<Work>,
}

pub struct Shared {
    id: u32,
    pub events: Events,
    /// Of these three, the painter is locked first, and the screen last.
    state: Mutex<State>,
    pub screen: Arc<Mutex<Screen>>,
    pub painter: Mutex<Painter>,
    /// Of the view that showed it last.
    redraw: Mutex<Option<Redraw>>,
}

/// What the user does with it, and the terminal itself.
pub struct State {
    pub ghostty: ghostty::Terminal,
    /// What fits the view that showed it last.
    fits: Option<Size>,
    /// What the app limits that to.
    max_size: Option<Grid>,
    /// What JavaScript knows of its size.
    told_size: (Grid, Option<Grid>),
    title: String,
    /// How far the first row is scrolled out, in physical pixels.
    pub row_offset: f64,
    pub is_focused: bool,
    /// How many physical pixels a logical one is.
    pub scale: f64,
    /// Where the cursor was drawn, in physical pixels from the first cell on the screen, and
    /// whether it blinks.
    pub cursor: (f64, f64),
    pub cursor_blinks: bool,
    /// Changes when the cursor moves, or something is typed.
    pub cursor_version: u64,
    /// What an input method hasn't finished.
    pub composed: String,
    /// Where the mouse is while it selects, and whether that goes on by itself.
    pub drag: Option<Drag>,
    scrolls_selection: bool,
    pub mouse: MouseState,
}

#[derive(Default)]
pub struct MouseState {
    /// Whether a button that's held was pressed to select.
    pub selects: bool,
    /// Those that are held, if the program heard of them.
    pub reported: Vec<ghostty::Button>,
    /// Where it is, in physical pixels, if links can be opened now.
    pub over: Option<(f64, f64)>,
    pub link: Option<Link>,
    pub pressed_link: Option<Link>,
    /// What's left of the wheel, in rows and columns.
    pub wheel: (f64, f64),
    /// Whether the program has it.
    pub is_wanted: bool,
}

/// Until a view or the app says another one.
const FIRST_SIZE: Size = Size {
    columns: 80,
    rows: 24,
    cell_width: 8,
    cell_height: 16,
};

impl State {
    /// Has to be called when it's drawn, with what fits.
    pub fn fit(&mut self, size: Size) {
        self.fits = Some(size);
        self.update_size();
    }

    fn update_size(&mut self) {
        let fits = self.fits.unwrap_or(FIRST_SIZE);
        let (columns, rows) = match (self.max_size, self.fits) {
            (None, _) => (fits.columns, fits.rows),
            // What fits isn't known yet.
            (Some(max), None) => max,
            (Some(max), Some(_)) => (fits.columns.min(max.0), fits.rows.min(max.1)),
        };
        let size = Size {
            columns,
            rows,
            ..fits
        };
        if self.ghostty.size() != size {
            self.ghostty.resize(size);
            self.find_link();
        }
    }

    /// Whether a place in the view is on the grid, in physical pixels. What's less than a cell next
    /// to it counts too, but not what's empty because of the app's limit.
    pub fn is_on_grid(&self, x: f64, y: f64) -> bool {
        let size = self.ghostty.size();
        let fits = self.fits.unwrap_or(size);
        let is_on = |place: f64, count: u16, all: u16, length: u32| {
            count >= all || place < f64::from(count) * f64::from(length)
        };
        is_on(x, size.columns, fits.columns, size.cell_width)
            && is_on(y, size.rows, fits.rows, size.cell_height)
    }

    /// Finds the link under the mouse again. Returns whether that's another one.
    pub fn find_link(&mut self) -> bool {
        let over = self.mouse.over.filter(|(x, y)| self.is_on_grid(*x, *y));
        let found = over.and_then(|(x, y)| {
            let (column, row) = self.ghostty.cell_at(x, y + self.row_offset);
            self.ghostty.link_at(column, row)
        });
        let is_other = found != self.mouse.link;
        self.mouse.link = found;
        is_other
    }

    /// Shows the end again.
    pub fn scroll_to_end(&mut self) {
        self.ghostty.scroll_to(u64::MAX);
        self.row_offset = 0.0;
    }
}

impl Terminal {
    fn new(id: u32, history: usize, can_copy: bool, events: Events) -> Result<Self, Error> {
        let screen = Arc::new(Mutex::new(Screen::new()));
        let ghostty = ghostty::Terminal::new(FIRST_SIZE, history, can_copy, Arc::clone(&screen));
        let shared = Arc::new(Shared {
            id,
            events,
            state: Mutex::new(State {
                ghostty,
                fits: None,
                max_size: None,
                told_size: ((FIRST_SIZE.columns, FIRST_SIZE.rows), None),
                title: String::new(),
                row_offset: 0.0,
                is_focused: false,
                scale: 1.0,
                cursor: (0.0, 0.0),
                cursor_blinks: false,
                cursor_version: 0,
                composed: String::new(),
                drag: None,
                scrolls_selection: false,
                mouse: MouseState::default(),
            }),
            screen,
            painter: Mutex::default(),
            redraw: Mutex::default(),
        });
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new().name("terminal".to_owned()).spawn({
            let shared = Arc::clone(&shared);
            move || shared.run(&receiver)
        })?;
        Ok(Self { shared, sender })
    }

    pub fn send(&self, work: Work) {
        // It only ends with this.
        let _ = self.sender.send(work);
    }

    /// Does something that the user wants, and sends the program what comes of it.
    pub fn change<T>(&self, then: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.shared.state.lock();
        let outcome = then(&mut state);
        let effects = state.ghostty.take_effects();
        self.shared.deliver(&mut state, effects);
        outcome
    }

    pub fn read<T>(&self, then: impl FnOnce(&State) -> T) -> T {
        then(&self.shared.state.lock())
    }

    /// Draws it again from now on with this.
    pub fn shown_with(&self, redraw: Redraw) {
        *self.shared.redraw.lock() = Some(redraw);
    }

    pub fn redraw(&self) {
        self.shared.redraw();
    }

    pub fn open_link(&self, link: Link) {
        let _ = self.shared.events.link.emit((self.shared.id, link.address));
    }

    pub fn paste(&self, text: &str) {
        self.change(|state| {
            state.ghostty.clear_selection();
            state.scroll_to_end();
            state.ghostty.paste(text);
        });
        self.redraw();
    }

    pub fn selected_text(&self) -> String {
        self.read(|state| state.ghostty.selected_text())
    }

    pub fn select_all(&self) {
        self.change(|state| state.ghostty.select_all());
        self.redraw();
    }

    pub fn clear_selection(&self) {
        self.change(|state| state.ghostty.clear_selection());
        self.redraw();
    }

    /// Scrolls down by this many rows, or up if it's negative.
    pub fn scroll_by(&self, rows: i64) {
        self.change(|state| {
            let row = state.ghostty.viewport().offset.saturating_add_signed(rows);
            state.ghostty.scroll_to(row);
            state.row_offset = 0.0;
            state.find_link();
        });
        self.redraw();
    }

    pub fn scroll_to_end(&self) {
        self.change(State::scroll_to_end);
        self.redraw();
    }

    /// Selects up to where the mouse is.
    pub fn drag(&self, drag: Drag) {
        let has_to_scroll = self.change(|state| {
            state.drag = Some(drag);
            let was_scrolling = state.scrolls_selection;
            state.scrolls_selection = state.ghostty.drag_selection(&drag);
            state.scrolls_selection && !was_scrolling
        });
        if has_to_scroll {
            self.send(Work::ScrollSelection);
        }
        self.redraw();
    }

    pub fn end_drag(&self) {
        self.change(|state| {
            state.ghostty.end_selection();
            state.drag = None;
            state.scrolls_selection = false;
        });
    }
}

impl Shared {
    fn redraw(&self) {
        if let Some(redraw) = &*self.redraw.lock() {
            redraw.request();
        }
    }

    /// Tells JavaScript what happened. The state stays locked, so that the program gets all of it
    /// in order.
    fn deliver(&self, state: &mut State, effects: Effects) {
        let Effects {
            data,
            has_bell,
            title,
            copied: _,
        } = effects;
        // Only the end of the app stops them.
        for Data { bytes, is_answer } in data {
            let data = (self.id, Bytes::from(bytes), is_answer);
            let _ = self.events.data.emit(data);
        }
        let to_grid = |size: Size| (size.columns, size.rows);
        let size = (to_grid(state.ghostty.size()), state.fits.map(to_grid));
        if size != state.told_size {
            state.told_size = size;
            let _ = self.events.resize.emit((self.id, size.0, size.1));
        }
        if has_bell {
            let _ = self.events.bell.emit(self.id);
        }
        if let Some(title) = title.filter(|title| *title != state.title) {
            state.title.clone_from(&title);
            let _ = self.events.title.emit((self.id, title));
        }
    }

    fn run(&self, receiver: &Receiver<Work>) {
        let mut is_clear_due = false;
        let mut compressed = None;
        let mut last_work = Instant::now();
        let mut last_scroll = last_work;
        let mut last_part = last_work;
        loop {
            // What has to be done without any output.
            let (next_scroll, next_release, next_compression) = {
                let state = self.state.lock();
                let has_history = compressed != Some(state.ghostty.compression_activity());
                (
                    state
                        .scrolls_selection
                        .then(|| last_scroll + SCROLL_INTERVAL),
                    state.ghostty.held_since().map(|since| since + MAX_HOLD),
                    has_history.then(|| (last_work + IDLE).max(last_part + COMPRESSION_INTERVAL)),
                )
            };
            let next = [next_scroll, next_release, next_compression];
            let work = match next.into_iter().flatten().min() {
                None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(next) => receiver.recv_timeout(next.saturating_duration_since(Instant::now())),
            };
            let is_over = |time: Option<Instant>| time.is_some_and(|time| time <= Instant::now());
            match work {
                Ok(Work::Write { output, is_replay }) => {
                    self.process(&output, is_replay, &mut is_clear_due);
                    let _ = self.events.written.emit(self.id);
                }
                Ok(Work::SetMaxSize(size)) => {
                    let mut state = self.state.lock();
                    state.max_size = size;
                    state.update_size();
                    let effects = state.ghostty.take_effects();
                    self.deliver(&mut state, effects);
                    drop(state);
                    self.redraw();
                }
                Ok(Work::Clear) => {
                    is_clear_due = true;
                    self.process(&[], false, &mut is_clear_due);
                }
                Ok(Work::Reset) => {
                    is_clear_due = false;
                    let mut state = self.state.lock();
                    state.ghostty.reset();
                    state.row_offset = 0.0;
                    drop(state);
                    self.redraw();
                }
                Ok(Work::ScrollSelection) => {}
                Err(RecvTimeoutError::Timeout) if is_over(next_scroll) => {
                    last_scroll = Instant::now();
                    self.scroll_selection();
                    continue;
                }
                Err(RecvTimeoutError::Timeout) if is_over(next_release) => {
                    self.state.lock().ghostty.release();
                    self.redraw();
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {
                    let mut state = self.state.lock();
                    let has_more = state.ghostty.compress();
                    last_part = Instant::now();
                    compressed = (!has_more).then(|| state.ghostty.compression_activity());
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
            last_work = Instant::now();
        }
    }

    fn process(&self, output: &[u8], is_replay: bool, is_clear_due: &mut bool) {
        let mut copied = None;
        let mut state = self.state.lock();
        let mut chunks = output.chunks(CHUNK);
        loop {
            let chunk = chunks.next().unwrap_or_default();
            if !chunk.is_empty() {
                state.ghostty.write(chunk);
            }
            if *is_clear_due && state.ghostty.is_between_sequences() {
                state.ghostty.clear();
                state.row_offset = 0.0;
                *is_clear_due = false;
            }
            let mut effects = state.ghostty.take_effects();
            if is_replay {
                effects = Effects {
                    title: effects.title,
                    ..Effects::default()
                };
            }
            copied = effects.copied.take().or(copied);
            self.deliver(&mut state, effects);
            state.find_link();
            // The screen stays as it is meanwhile.
            if state.ghostty.held_since().is_none() {
                self.redraw();
            }
            if chunks.len() == 0 {
                break;
            }
            // Others that wait for it get it first.
            MutexGuard::bump(&mut state);
        }
        drop(state);
        if let Some(text) = copied {
            let content = Content {
                text: Some(text),
                ..Content::default()
            };
            // Nobody waits for it.
            let _ = clipboard::write(content);
        }
    }

    fn scroll_selection(&self) {
        let mut state = self.state.lock();
        state.scrolls_selection = match state.drag {
            Some(drag) => state.ghostty.scroll_selection(&drag),
            None => false,
        };
        state.row_offset = 0.0;
        drop(state);
        self.redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Size = Size {
        columns: 30,
        rows: 10,
        cell_width: 10,
        cell_height: 20,
    };

    fn terminal() -> Terminal {
        Terminal::new(1, 100, false, Events::default()).unwrap()
    }

    fn write(terminal: &Terminal, output: &str) {
        terminal.send(Work::Write {
            output: output.to_owned().into(),
            is_replay: false,
        });
    }

    /// Waits until all that was sent is done, and then reads something.
    #[track_caller]
    fn after_all<T>(terminal: &Terminal, then: impl Fn(&State) -> T) -> T {
        write(terminal, "\x1b]0;done\x07");
        let start = Instant::now();
        while terminal.read(|state| state.title != "done") {
            assert!(start.elapsed() < Duration::from_secs(10), "it's stuck");
            thread::sleep(Duration::from_millis(1));
        }
        let found = terminal.read(then);
        terminal.change(|state| state.title.clear());
        found
    }

    #[track_caller]
    fn limit(terminal: &Terminal, size: Option<Grid>) -> Grid {
        terminal.send(Work::SetMaxSize(size));
        // What fits isn't something else because of it.
        let (size, fits) = after_all(terminal, |state| state.told_size);
        assert_eq!(fits, terminal.read(|state| state.fits).map(|_| (30, 10)));
        size
    }

    #[test]
    fn has_the_smaller_size() {
        let terminal = terminal();
        terminal.change(|state| state.fit(VIEW));
        assert_eq!(limit(&terminal, Some((20, 50))), (20, 10));
        assert_eq!(limit(&terminal, Some((50, 5))), (30, 5));
        assert_eq!(limit(&terminal, Some((20, 5))), (20, 5));
        assert_eq!(limit(&terminal, Some((50, 50))), (30, 10));
        assert_eq!(limit(&terminal, Some((20, 5))), (20, 5));
        assert_eq!(limit(&terminal, None), (30, 10));
    }

    #[test]
    fn the_view_changes_while_it_is_limited() {
        let terminal = terminal();
        terminal.change(|state| state.fit(VIEW));
        limit(&terminal, Some((20, 5)));
        for (columns, rows, expected) in [(40, 12, (20, 5)), (15, 12, (15, 5)), (40, 3, (20, 3))] {
            terminal.change(|state| {
                state.fit(Size {
                    columns,
                    rows,
                    ..VIEW
                });
            });
            let told = terminal.read(|state| state.told_size);
            assert_eq!(told, (expected, Some((columns, rows))));
        }
    }

    #[test]
    fn can_be_limited_before_it_is_shown() {
        let terminal = terminal();
        assert_eq!(limit(&terminal, Some((120, 5))), (120, 5));
        assert_eq!(limit(&terminal, None), (80, 24));
        limit(&terminal, Some((20, 50)));
        terminal.change(|state| state.fit(VIEW));
        let told = terminal.read(|state| state.told_size);
        assert_eq!(told, ((20, 10), Some((30, 10))));
    }

    #[test]
    fn output_is_processed_at_its_size() {
        let terminal = terminal();
        terminal.change(|state| state.fit(VIEW));
        // The last column is where the cursor stops, and its letter stays there. A lot of output
        // comes first, so that it's drawn before the limit's turn.
        let mark = |letter| format!("\x1b[999G{letter}\r\n");
        write(&terminal, &"\x1b[H\x1b[2J".repeat(100_000));
        write(&terminal, &mark('a'));
        terminal.send(Work::SetMaxSize(Some((20, 5))));
        write(&terminal, &mark('b'));
        terminal.send(Work::SetMaxSize(None));
        write(&terminal, &mark('c'));
        for _ in 0..10 {
            terminal.change(|state| state.fit(VIEW));
        }
        let columns = after_all(&terminal, |state| {
            let find = |wanted| {
                (0..4)
                    .flat_map(|row| (0..30).map(move |column| (column, row)))
                    .find(|(column, row)| state.ghostty.letter(*column, *row) == Some(wanted))
                    .map(|(column, row)| column + 30 * row as u16)
            };
            ['a', 'b', 'c'].map(find)
        });
        assert_eq!(columns, [Some(29), Some(49), Some(89)], "{columns:?}");
    }

    #[test]
    fn knows_what_is_next_to_a_limited_grid() {
        let terminal = terminal();
        terminal.change(|state| state.fit(VIEW));
        let is_on = |x, y| terminal.read(|state| state.is_on_grid(x, y));
        // Less than a cell is left over there.
        assert!(is_on(305.0, 205.0));
        limit(&terminal, Some((20, 50)));
        assert!(is_on(199.0, 205.0) && !is_on(200.0, 0.0));
        limit(&terminal, Some((20, 5)));
        assert!(is_on(199.0, 99.0) && !is_on(199.0, 100.0));

        // Links there aren't under the mouse.
        write(&terminal, "https://example.org/a");
        let finds_at = |x| {
            after_all(&terminal, |_| ());
            terminal.change(|state| {
                state.mouse.over = Some((x, 5.0));
                state.find_link();
                state.mouse.link.is_some()
            })
        };
        assert!(finds_at(195.0) && !finds_at(205.0));
    }
}
