//! Uses an app by what's in its windows, instead of by where that is.

use std::time::{Duration, Instant};

use crate::{
    App, Key, Progress,
    elements::{Area, Element, Elements, Query, Role, State},
    screen_reader::{Act, ScreenReader},
};

/// How long something has to stay where it is before it's clicked.
const STILL_TIME: Duration = Duration::from_millis(50);

/// The same when it may still have to be scrolled into view.
const SCROLL_TIME: Duration = Duration::from_millis(500);

/// How far apart the edges of areas can be that are at the same place.
const ROUNDING: f64 = 2.0;

/// How long several elements that match may be there, for one that replaces another.
const AMBIGUOUS_TIME: Duration = Duration::from_secs(5);

/// How many elements a problem mentions.
const MENTIONED: usize = 5;

/// How many a window can have to be printed when nothing else says what's there.
const FEW: usize = 20;

/// How a drag gets to its end. Going straight there would skip what apps do meanwhile.
const DRAG_STEPS: i32 = 10;
const DRAG_STEP_TIME: Duration = Duration::from_millis(10);

/// What an element is needed for.
#[derive(Clone, Copy, PartialEq)]
enum Purpose {
    Press,
    /// Also works if it's disabled, to find out why.
    Hover,
    /// The end of a drag. It isn't scrolled into view, which could move the start.
    Drop,
}

/// Why it can't go on yet.
enum Problem {
    /// Nothing matches.
    None(Box<Query>),
    /// Several do. Waiting any longer doesn't help much.
    Several(Box<Query>),
    Other(String),
}

impl Problem {
    /// Explains it with what's in the windows: all of that, or only what may help.
    fn explain(&self, elements: &Elements, is_brief: bool) -> String {
        let problem = match self {
            Self::None(query) => format!("there's no {query}"),
            Self::Several(query) => {
                format!("there are {} of {query}", elements.all(&**query).len())
            }
            Self::Other(problem) => problem.clone(),
        };
        if !is_brief {
            return format!("{problem}. The windows have:\n{elements}");
        }
        match self {
            Self::None(query) => {
                let same = elements.all(query.without_number());
                if !same.is_empty() {
                    let count = same.len();
                    return format!("{problem}, only {count}:\n{}", tell(elements, &same));
                }
                let mut text = format!("{problem}.");
                if let Some(modal) = elements.modal() {
                    text += &format!(" {modal} is in front of the rest of the window.");
                }
                let mut closest: Vec<_> = elements.closest(query);
                closest.truncate(MENTIONED);
                if !closest.is_empty() {
                    text += " The closest are:";
                    for element in closest {
                        text += &format!("\n  {element}");
                    }
                } else if elements.0.len() <= FEW {
                    text += &format!(" The windows have:\n{elements}");
                } else {
                    let count = elements.0.len();
                    text += &format!(" `elements` prints the {count} that are there.");
                }
                text
            }
            Self::Several(query) => {
                format!("{problem}:\n{}", tell(elements, &elements.all(&**query)))
            }
            Self::Other(_) => problem,
        }
    }
}

/// A line for each of these elements, to choose from.
fn tell(all: &Elements, some: &[&Element]) -> String {
    let told = some.iter().take(MENTIONED);
    let mut lines: Vec<_> = told.map(|one| format!("  {}", all.tell(one))).collect();
    if let more @ 1.. = some.len().saturating_sub(MENTIONED) {
        lines.push(format!("  and {more} more"));
    }
    lines.join("\n")
}

/// These wait for the element. The first one starts a screen reader, which the app can
/// know of.
impl App {
    /// Clicks in the middle of an element, once it's there, enabled, no longer moving and not
    /// behind something else that can be pressed. It's scrolled into view first. What it's in
    /// becomes the window that everything is about.
    #[track_caller]
    pub fn click_on(&mut self, query: impl Into<Query>) {
        let (x, y) = self.settle(&query.into(), Purpose::Press);
        self.click(x, y);
    }

    /// The same with the right button.
    #[track_caller]
    pub fn right_click_on(&mut self, query: impl Into<Query>) {
        let (x, y) = self.settle(&query.into(), Purpose::Press);
        self.right_click(x, y);
    }

    /// Moves the mouse to the middle of an element, like [`App::click_on`], and leaves it there.
    /// The element can be disabled.
    #[track_caller]
    pub fn hover_on(&mut self, query: impl Into<Query>) {
        let (x, y) = self.settle(&query.into(), Purpose::Hover);
        self.move_mouse(x, y);
    }

    /// Drags an element by its middle, this far to the right and down.
    #[track_caller]
    pub fn drag_by(&mut self, query: impl Into<Query>, x: i32, y: i32) {
        let from = self.settle(&query.into(), Purpose::Press);
        self.drag(from, (x, y));
    }

    /// The same, and says whether an element changed.
    pub(crate) fn drag_by_changes(&mut self, query: &Query, x: i32, y: i32) -> bool {
        let from = self.settle(query, Purpose::Press);
        self.changes(from, (x, y), |app| app.drag(from, (x, y)))
    }

    /// Drags an element to another in the same window, by their middles. That one has to be in
    /// view then.
    #[track_caller]
    pub fn drag_to(&mut self, query: impl Into<Query>, to: impl Into<Query>) {
        let (from, by) = self.settle_both(&query.into(), &to.into());
        self.drag(from, by);
    }

    /// The same, and says whether an element changed.
    pub(crate) fn drag_to_changes(&mut self, query: &Query, to: &Query) -> bool {
        let (from, by) = self.settle_both(query, to);
        self.changes(from, by, |app| app.drag(from, by))
    }

    /// Where the first element is, and how far away the second.
    #[track_caller]
    fn settle_both(&mut self, query: &Query, to: &Query) -> ((u32, u32), (i32, i32)) {
        self.settle(query, Purpose::Press);
        let window = self.compositor.current;
        let to = self.settle(to, Purpose::Drop);
        assert_eq!(
            self.compositor.current, window,
            "they're in different windows"
        );
        // It may have moved while waiting for the other.
        let from = self.settle(query, Purpose::Press);
        let distance = |from: u32, to: u32| to as i32 - from as i32;
        (from, (distance(from.0, to.0), distance(from.1, to.1)))
    }

    /// Whether anything is different about the elements after something is done with the mouse
    /// at a place, which moves it by this much, other than what has the keyboard.
    fn changes(&mut self, (x, y): (u32, u32), by: (i32, i32), act: impl FnOnce(&mut Self)) -> bool {
        let look = |app: &mut Self| {
            app.wait_until_still();
            let elements = app.elements();
            let elements = elements.iter().cloned().map(|mut one| {
                one.states.retain(|state| *state != State::Focused);
                one
            });
            elements.collect::<Vec<_>>()
        };
        // What the mouse does by being somewhere doesn't count, so it's at the same place both times.
        self.move_mouse(x, y);
        let before = look(self);
        act(self);
        self.move_mouse(x, y);
        let has_changed = before != look(self);
        self.move_mouse_around(x as i32 + by.0, y as i32 + by.1);
        has_changed
    }

    fn drag(&mut self, (from_x, from_y): (u32, u32), (x, y): (i32, i32)) {
        self.move_mouse(from_x, from_y);
        self.press();
        self.run_for(DRAG_STEP_TIME);
        for step in 1..=DRAG_STEPS {
            let along = |from: u32, by: i32| from as i32 + by * step / DRAG_STEPS;
            self.move_mouse_around(along(from_x, x), along(from_y, y));
            self.run_for(DRAG_STEP_TIME);
        }
        self.release();
    }

    /// Clicks on a field or a terminal, and types a text at the end of what's in it.
    #[track_caller]
    pub fn type_into(&mut self, query: impl Into<Query>, text: &str) {
        let query = query.into();
        let (x, y) = self.settle(&query, Purpose::Press);
        self.click(x, y);
        // By what it is and not by the query, which can be about its state.
        let path = self.wait_for_element(&query).path;
        let is_focused = |element: &Element| element.path == path && element.is(State::Focused);
        let elements = self.look(|elements| {
            if elements.iter().any(is_focused) {
                Ok(elements.clone())
            } else {
                let problem = format!("{query} doesn't get the keyboard");
                Err(Problem::Other(problem))
            }
        });
        let field = elements.iter().find(|element| is_focused(element));
        // In a terminal, that's up to its program.
        let field = field.filter(|field| field.role != Role::Terminal);
        let content = field.and_then(|field| field.content.as_deref());
        if content.is_some_and(|content| !content.is_empty()) {
            self.press_key(&[Key::Ctrl], Key::End);
        }
        self.commit(text);
    }

    /// Types a text into the field or the terminal that has the keyboard, at the cursor.
    #[track_caller]
    pub fn type_text(&mut self, text: &str) {
        let is_typed_into =
            |element: &Element| element.is(State::Focused) && element.content.is_some();
        self.look(|elements| {
            if elements.iter().any(is_typed_into) {
                Ok(())
            } else {
                let problem = "no field or terminal has the keyboard";
                Err(Problem::Other(problem.to_owned()))
            }
        });
        self.commit(text);
    }

    /// Turns the wheel over an element, like [`App::turn_wheel`].
    #[track_caller]
    pub fn scroll_on(&mut self, query: impl Into<Query>, clicks: i32) {
        let (x, y) = self.settle(&query.into(), Purpose::Press);
        self.move_mouse(x, y);
        self.turn_wheel(clicks);
    }

    /// The same, and says whether an element changed.
    #[track_caller]
    pub(crate) fn scroll_changes(&mut self, query: &Query, clicks: i32) -> bool {
        let at = self.settle(query, Purpose::Press);
        self.changes(at, (0, 0), |app| app.turn_wheel(clicks))
    }

    /// Waits until there's exactly one such element.
    #[track_caller]
    pub fn wait_for_element(&mut self, query: impl Into<Query>) -> Element {
        let query = query.into();
        self.look(|elements| find(elements, &query).cloned())
    }

    /// Waits until there's at least one such element.
    #[track_caller]
    pub fn wait_until_there(&mut self, query: impl Into<Query>) {
        let query = query.into();
        self.look(|elements| {
            if elements.has(&query) {
                Ok(())
            } else {
                Err(Problem::None(query.clone().into()))
            }
        });
    }

    /// Waits until there's at least one such element, and returns them with what's in them.
    #[track_caller]
    pub(crate) fn parts(&mut self, query: &Query) -> Elements {
        self.look(|elements| {
            let parts = elements.parts(query);
            if parts.0.is_empty() {
                Err(Problem::None(query.clone().into()))
            } else {
                Ok(parts)
            }
        })
    }

    /// Waits until there's no such element anymore.
    #[track_caller]
    pub fn wait_until_gone(&mut self, query: impl Into<Query>) {
        let query = query.into();
        self.look(|elements| {
            if elements.has(&query) {
                Err(Problem::Other(format!("{query} is still there")))
            } else {
                Ok(())
            }
        });
    }

    /// Waits until what's in the windows meets a condition.
    #[track_caller]
    pub fn wait_for_elements(&mut self, condition: impl Fn(&Elements) -> bool) -> Elements {
        self.look(|elements| {
            if condition(elements) {
                Ok(elements.clone())
            } else {
                let problem = "the windows never had what the test waits for";
                Err(Problem::Other(problem.to_owned()))
            }
        })
    }

    /// All that's in the windows now. It can be printed, to find out what to look for.
    #[track_caller]
    pub fn elements(&mut self) -> Elements {
        self.wait_for_elements(|_| true)
    }

    /// Starts a screen reader, unless one runs, and waits until the app has told it that it's
    /// there.
    #[track_caller]
    pub fn start_screen_reader(&mut self) -> ScreenReader {
        if let Some(reader) = &self.screen_reader {
            return reader.clone();
        }
        // It's taken out for the wait, which needs the rest.
        let mut desktop = self
            .desktop
            .take()
            .expect("there's no screen reader on a bus of the test's own");
        desktop.set_screen_reader(true);
        let mut reader = None;
        self.run_until(
            || {
                reader = desktop.next_reader();
                reader.is_some()
            },
            || "the app doesn't tell screen readers about itself".to_owned(),
        );
        self.desktop = Some(desktop);
        self.screen_reader.clone_from(&reader);
        reader.unwrap()
    }

    /// Stops it, and waits until the app has noticed.
    #[track_caller]
    pub fn stop_screen_reader(&mut self) {
        let Some(reader) = self.screen_reader.take() else {
            return;
        };
        if let Some(desktop) = &self.desktop {
            desktop.set_screen_reader(false);
        }
        self.run_until(
            || !reader.is_connected(),
            || "the app still talks to the screen reader".to_owned(),
        );
    }

    /// Waits until an element can be used, and makes its window the current one. Returns where
    /// it is.
    #[track_caller]
    fn settle(&mut self, query: &Query, purpose: Purpose) -> (u32, u32) {
        let reader = self.start_screen_reader();
        let scale = self.compositor.scale();
        let mut last: Option<(Element, Instant)> = None;
        let mut has_scrolled = purpose == Purpose::Drop;
        let (window, at) = self.look(|elements| {
            let element = find(elements, query)?;
            if purpose == Purpose::Press && element.is(State::Disabled) {
                last = None;
                return Err(Problem::Other(format!("{query} is disabled")));
            }
            // It moves, or it's another one than before.
            let since = match &last {
                Some((last, since)) if last.path == element.path && last.area == element.area => {
                    *since
                }
                _ => Instant::now(),
            };
            last = Some((element.clone(), since));
            // What cuts it off can only be something around it, which doesn't have to.
            let shown = elements
                .around(element)
                .fold(element.area, |shown, around| shown.intersect(&around.area));
            let is_cut = element.area.width - shown.width > ROUNDING
                || element.area.height - shown.height > ROUNDING;
            if is_cut && !has_scrolled {
                has_scrolled = true;
                // It does nothing if it's in view.
                let _ = reader.act_at(&element.path, Act::ScrollTo);
                last = None;
                return Err(Problem::Other(format!("{query} is out of view")));
            }
            if since.elapsed() < if is_cut { SCROLL_TIME } else { STILL_TIME } {
                return Err(Problem::Other(format!("{query} keeps moving")));
            }
            let window = elements.around(element).last();
            let window = window.map_or(element.area, |window| window.area);
            let shown = if purpose == Purpose::Drop {
                shown
            } else {
                element.area.intersect(&window)
            };
            if shown.is_empty() {
                return Err(Problem::Other(format!("{query} is out of view")));
            }
            let at = shown.middle();
            if let Some(other) = in_front(&reader, scale, elements, element, at)? {
                return Err(Problem::Other(format!("{query} is behind {other}")));
            }
            Ok((element.window, at))
        });
        self.use_window(window);
        at
    }

    /// Looks at what's in the windows until that has a result.
    #[track_caller]
    fn look<T>(&mut self, mut find: impl FnMut(&Elements) -> Result<T, Problem>) -> T {
        let reader = self.start_screen_reader();
        let deadline = Instant::now() + self.timeout;
        let mut ambiguous_since = None;
        let mut last = Elements::default();
        loop {
            // It fails when something in it goes away meanwhile.
            let problem = match reader.read() {
                Ok(elements) if elements.0.is_empty() => {
                    Problem::Other("the app has no window".to_owned())
                }
                Ok(mut elements) => {
                    self.scale(&mut elements);
                    let found = find(&elements);
                    last = elements;
                    match found {
                        Ok(found) => return found,
                        Err(problem) => problem,
                    }
                }
                Err(error) => Problem::Other(error.to_string()),
            };
            let now = Instant::now();
            let deadline = if let Problem::Several(_) = problem {
                let since = *ambiguous_since.get_or_insert(now);
                deadline.min(since + AMBIGUOUS_TIME)
            } else {
                ambiguous_since = None;
                deadline
            };
            if now >= deadline {
                panic!("{}", problem.explain(&last, self.is_brief));
            }
            // The app doesn't say when that changes.
            let next = now + Duration::from_millis(5);
            loop {
                match self.run(next) {
                    Progress::Ran => {}
                    Progress::TimedOut => break,
                    Progress::Exited => panic!("the app ended: {}", self.process.wait().unwrap()),
                }
            }
        }
    }

    /// Changes their areas from the pixels of the screen to those of the mouse.
    fn scale(&self, elements: &mut Elements) {
        let scale = self.compositor.scale();
        for element in &mut elements.0 {
            let Area {
                x,
                y,
                width,
                height,
            } = element.area;
            element.area = Area {
                x: x / scale,
                y: y / scale,
                width: width / scale,
                height: height / scale,
            };
        }
    }
}

/// What would be clicked instead of an element at a point. Texts and pictures don't count, as
/// the mouse may go through them. What screen readers aren't told about isn't found.
fn in_front<'a>(
    reader: &ScreenReader,
    scale: f64,
    elements: &'a Elements,
    element: &Element,
    (x, y): (u32, u32),
) -> Result<Option<&'a Element>, Problem> {
    let window = elements.around(element).last().unwrap_or(element);
    // The mouse is in the middle of a pixel.
    let to_screen = |place: u32| ((f64::from(place) + 0.5) * scale) as i32;
    let path = reader
        .element_at(&window.path, (to_screen(x), to_screen(y)))
        .map_err(|error| Problem::Other(error.to_string()))?;
    let Some(front) = elements.iter().find(|other| other.path == path) else {
        return Ok(None);
    };
    let is_same = |a: &Element, b: &Element| a.path == b.path;
    let is_part = is_same(front, element)
        || elements
            .around(front)
            .any(|around| is_same(around, element))
        || elements
            .around(element)
            .any(|around| is_same(around, front));
    Ok((front.is_pressable && !is_part).then_some(front))
}

fn find<'a>(elements: &'a Elements, query: &Query) -> Result<&'a Element, Problem> {
    match elements.all(query)[..] {
        [element] => Ok(element),
        [] => Err(Problem::None(query.clone().into())),
        _ => Err(Problem::Several(query.clone().into())),
    }
}
