//! Uses an app by what's in its windows, instead of by where that is.

use std::time::{Duration, Instant};

use crate::{
    App, Key, Progress,
    elements::{Area, Element, Elements, Query, State},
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

/// Why an element isn't found.
enum Problem {
    Missing(String),
    /// Waiting any longer doesn't help much.
    Ambiguous(String),
}

/// These wait for the element. The first one starts a screen reader, which the app can
/// know of.
impl App {
    /// Clicks in the middle of an element, once it's there, enabled, no longer moving and not
    /// behind something else that can be pressed. It's scrolled into view first. What it's in becomes the window that everything is about.
    #[track_caller]
    pub fn click_on(&mut self, query: impl Into<Query>) {
        let (x, y) = self.settle(&query.into());
        self.click(x, y);
    }

    /// Clicks on a field, and types a text at the end of what's in it.
    #[track_caller]
    pub fn type_into(&mut self, query: impl Into<Query>, text: &str) {
        let query = query.into();
        let (x, y) = self.settle(&query);
        self.click(x, y);
        // By what it is and not by the query, which can be about its state.
        let path = self.wait_for_element(&query).path;
        let is_focused = |element: &Element| element.path == path && element.is(State::Focused);
        let elements = self.look(|elements| {
            if elements.iter().any(is_focused) {
                Ok(elements.clone())
            } else {
                let problem = format!("{query} doesn't get the keyboard");
                Err(Problem::Missing(problem))
            }
        });
        self.wait_for_typing(|typing| typing.is_enabled);
        let field = elements.iter().find(|element| is_focused(element));
        let content = field.and_then(|field| field.content.as_deref());
        if content.is_some_and(|content| !content.is_empty()) {
            self.press_key(&[Key::Ctrl], Key::End);
        }
        self.commit(text);
    }

    /// Types a text into the field that has the keyboard, at the cursor.
    #[track_caller]
    pub fn type_text(&mut self, text: &str) {
        let is_typed_into =
            |element: &Element| element.is(State::Focused) && element.content.is_some();
        self.look(|elements| {
            if elements.iter().any(is_typed_into) {
                Ok(())
            } else {
                let problem = "no field has the keyboard";
                Err(Problem::Missing(problem.to_owned()))
            }
        });
        self.wait_for_typing(|typing| typing.is_enabled);
        self.commit(text);
    }

    /// Turns the wheel over an element, like [`App::turn_wheel`].
    #[track_caller]
    pub fn scroll_on(&mut self, query: impl Into<Query>, clicks: i32) {
        let (x, y) = self.settle(&query.into());
        self.move_mouse(x, y);
        self.turn_wheel(clicks);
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
                Err(Problem::Missing(format!("there's no {query}")))
            }
        });
    }

    /// Waits until there's no such element anymore.
    #[track_caller]
    pub fn wait_until_gone(&mut self, query: impl Into<Query>) {
        let query = query.into();
        self.look(|elements| {
            if elements.has(&query) {
                Err(Problem::Missing(format!("{query} is still there")))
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
                Err(Problem::Missing(problem.to_owned()))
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

    /// Waits until an element can be clicked, and makes its window the current one. Returns
    /// where it is.
    #[track_caller]
    fn settle(&mut self, query: &Query) -> (u32, u32) {
        let reader = self.start_screen_reader();
        let scale = self.compositor.scale();
        let mut last: Option<(Element, Instant)> = None;
        let mut has_scrolled = false;
        let (window, at) = self.look(|elements| {
            let element = find(elements, query)?;
            if element.is(State::Disabled) {
                last = None;
                return Err(Problem::Missing(format!("{query} is disabled")));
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
                return Err(Problem::Missing(format!("{query} is out of view")));
            }
            if since.elapsed() < if is_cut { SCROLL_TIME } else { STILL_TIME } {
                return Err(Problem::Missing(format!("{query} keeps moving")));
            }
            let window = elements.around(element).last();
            let window = window.map_or(element.area, |window| window.area);
            let shown = element.area.intersect(&window);
            if shown.is_empty() {
                return Err(Problem::Missing(format!("{query} is out of view")));
            }
            let at = shown.middle();
            if let Some(other) = in_front(&reader, scale, elements, element, at)? {
                return Err(Problem::Missing(format!("{query} is behind {other}")));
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
                    Problem::Missing("the app has no window".to_owned())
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
                Err(error) => Problem::Missing(error.to_string()),
            };
            let now = Instant::now();
            let (problem, deadline) = match problem {
                Problem::Missing(problem) => {
                    ambiguous_since = None;
                    (problem, deadline)
                }
                Problem::Ambiguous(problem) => {
                    let since = *ambiguous_since.get_or_insert(now);
                    (problem, deadline.min(since + AMBIGUOUS_TIME))
                }
            };
            assert!(now < deadline, "{problem}. The windows have:\n{last}");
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
        .map_err(|error| Problem::Missing(error.to_string()))?;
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
        [] => Err(Problem::Missing(format!("there's no {query}"))),
        ref several => {
            let count = several.len();
            Err(Problem::Ambiguous(format!(
                "there are {count} of {query}: say which with its role, a state or its number"
            )))
        }
    }
}
