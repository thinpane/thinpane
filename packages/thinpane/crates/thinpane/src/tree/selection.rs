//! What's selected in a `Text` that allows it, or in several that are in a selection area.

use std::time::{Duration, Instant};

use kurbo::{Affine, Point, Rect, Size, Vec2};
use peniko::Color;
use thinpane_runtime::{SelectedRows, SelectionRole};
use thinpane_text::{Editor, Highlight, Motion, Spot, Unit};

use super::{Target, Text, ViewTree, placement, size};
use crate::{colors, keys::Edit, menu::Offer};

/// What views in text are, which can't be copied as text.
const VIEW: char = '\u{fffc}';

/// By how much views can overlap and still be one below the other, for rounding errors.
const OVERLAP: f64 = 0.5;

/// How fast a view scrolls while the mouse is held past its edge, in logical pixels a second:
/// at least, more for each pixel that it's away and each second that it's held, and at most.
/// It can't get away from the edge of the screen.
const MIN_SPEED: f64 = 200.0;
const SPEED_PER_PIXEL: f64 = 15.0;
const SPEED_PER_SECOND: f64 = 400.0;
const MAX_SPEED: f64 = 4000.0;

/// How wide a selected line break is where a text is empty, as a part of its height and in
/// logical pixels at most. In other texts, Parley gives it about the same width.
const LINE_BREAK_WIDTH: f64 = 0.25;
const MAX_LINE_BREAK_WIDTH: f64 = 8.0;

/// It doesn't jump after a frame that took longer.
const LONGEST_FRAME: Duration = Duration::from_millis(50);

pub struct Selection {
    /// The view that was pressed, which can be next to the texts.
    pressed: i32,
    /// The view whose texts can be selected together, if there's one.
    area: Option<i32>,
    /// The texts from the first to the last one, as they're read. There's always one. In a
    /// list, those between the ends are only the ones that are mounted.
    parts: Vec<Part>,
    /// Whether it started in the last one.
    is_backwards: bool,
    unit: Unit,
    /// Where in the window the cursor was before keys moved it up or down.
    column: Option<f64>,
    /// The rows it ends in that the app was last told aren't mounted.
    unmounted: Vec<String>,
}

/// What's selected in one text.
struct Part {
    /// The view with the text, unless it's in a row that isn't mounted.
    tag: Option<i32>,
    /// Nothing is ever typed in it.
    editor: Editor,
    /// Where it is, if that's in a list.
    row: Option<Row>,
}

/// Where a text is in a list. Its row can be in another view later, or in none.
struct Row {
    /// There's none before all rows and after them.
    id: Option<String>,
    index: i32,
    /// Which of the texts in the row it is.
    nth: usize,
    /// All of those, and what they cover. They're only there for the ends of a selection.
    texts: Vec<(Rect, String)>,
}

/// A text that can be selected, and what its view covers in the window.
struct Place {
    tag: i32,
    area: Rect,
    row: Option<RowPlace>,
}

struct RowPlace {
    /// The view of the row.
    tag: i32,
    index: i32,
    nth: usize,
}

/// Which of the texts in an area comes first. In a list, it's the row and the text in it.
type Order = (i32, usize);

impl Selection {
    /// In one text, for now.
    fn new(pressed: i32, area: Option<i32>, part: Part, unit: Unit) -> Self {
        Self {
            pressed,
            area,
            parts: vec![part],
            is_backwards: false,
            unit,
            column: None,
            unmounted: Vec::new(),
        }
    }

    /// The first and the last text.
    fn edges(&self) -> (&Part, &Part) {
        (&self.parts[0], &self.parts[self.last()])
    }

    /// The area, if that has a list.
    fn list(&self) -> Option<i32> {
        self.area.filter(|_| self.parts[0].row.is_some())
    }

    /// The text it started in.
    fn anchor(&self) -> &Part {
        &self.parts[if self.is_backwards { self.last() } else { 0 }]
    }

    /// The text with the end that moves.
    fn focus(&self) -> &Part {
        &self.parts[if self.is_backwards { 0 } else { self.last() }]
    }

    fn focus_mut(&mut self) -> &mut Part {
        let index = if self.is_backwards { 0 } else { self.last() };
        &mut self.parts[index]
    }

    fn last(&self) -> usize {
        self.parts.len() - 1
    }

    fn ends(&self) -> [Option<i32>; 2] {
        [self.anchor().tag, self.focus().tag]
    }

    /// In a list, the rows it starts and ends in, if there can be others between them.
    fn distant_rows(&self) -> Option<(&Row, &Row)> {
        let (first, last) = self.edges();
        let (first, last) = first.row.as_ref().zip(last.row.as_ref())?;
        let is_past = first.id.is_none() || last.id.is_none();
        let is_close = !is_past && last.index - first.index <= 1;
        (!is_close && first.index != last.index).then_some((first, last))
    }
}

impl Part {
    fn new(tag: i32, text: &Text) -> Self {
        let mut editor = Editor::new(text.layout.text().to_owned(), false);
        editor.set_layout(text.layout.clone());
        Self {
            tag: Some(tag),
            editor,
            row: None,
        }
    }

    /// Before all rows of a list, or after them.
    fn past_rows(is_after: bool) -> Self {
        Self {
            tag: None,
            editor: Editor::new(String::new(), false),
            row: Some(Row {
                id: None,
                index: if is_after { i32::MAX } else { i32::MIN },
                nth: 0,
                texts: Vec::new(),
            }),
        }
    }

    fn order(&self, places: &[Place]) -> Option<Order> {
        if let Some(row) = &self.row {
            return Some((row.index, row.nth));
        }
        let index = places
            .iter()
            .position(|place| Some(place.tag) == self.tag)?;
        Some((0, index))
    }

    /// Takes a new layout of the text. Returns false if what's selected isn't in it any
    /// more.
    fn follow(&mut self, text: &Text) -> bool {
        let new = text.layout.text();
        let end = self.editor.selection().end;
        let is_kept = text.selectable && new.get(..end) == self.editor.text().get(..end);
        if is_kept {
            if new != self.editor.text() {
                self.editor.set_text(new.to_owned());
            }
            self.editor.set_layout(text.layout.clone());
        }
        is_kept
    }
}

/// The order of a place, which has an index among all of them.
fn order((index, place): (usize, &Place)) -> Order {
    let row = place.row.as_ref();
    row.map_or((0, index), |row| (row.index, row.nth))
}

impl Text {
    pub(super) fn can_select(&self) -> bool {
        self.selectable && !self.layout.text().is_empty()
    }
}

impl ViewTree {
    /// Starts to select where the mouse was pressed, or goes on up to there with
    /// `extend`. Outside of text and selection areas, nothing is selected any more.
    pub fn press_selection(
        &mut self,
        target: Option<Target>,
        position: Point,
        unit: Unit,
        extend: bool,
    ) {
        let last = self.selection.take();
        let Some((target, (tag, area))) =
            target.and_then(|target| Some((target, self.find_text(target.tag, position)?)))
        else {
            return;
        };
        let is_same = |last: &Selection| match area {
            Some(_) => last.area == area,
            None => last.anchor().tag == Some(tag),
        };
        self.selection = if let Some(mut last) = last.filter(|last| extend && is_same(last)) {
            last.pressed = target.tag;
            last.unit = Unit::Character;
            Some(self.extend_selection(last, position, true))
        } else {
            self.part_in(area, tag).map(|(mut part, places)| {
                part.editor.press(self.spot(tag, area, position), unit);
                let mut selection = Selection::new(target.tag, area, part, unit);
                self.remember_rows(&mut selection, &places);
                selection
            })
        };
    }

    /// The text to select in when a view is pressed, and the selection area it's in. Next to
    /// text in one, it's the closest.
    fn find_text(&self, pressed: i32, position: Point) -> Option<(i32, Option<i32>)> {
        let area = self.area_around(pressed);
        if self.text(pressed).is_some_and(Text::can_select) {
            return Some((pressed, self.selection_area(pressed)));
        }
        let mut tag = pressed;
        while Some(tag) != area {
            let view = self.views.get(&tag)?;
            let is_focusable = view.data.as_ref().is_some_and(|data| data.focusable);
            if is_focusable || view.input.is_some() {
                return None;
            }
            tag = view.parent?;
        }
        let places = self.places(area?);
        Some((places[nearest(&places, position)?].tag, area))
    }

    /// The nearest selection area around a view.
    fn area_around(&self, mut tag: i32) -> Option<i32> {
        while !matches!(self.role(tag), SelectionRole::Area | SelectionRole::List) {
            tag = self.views.get(&tag)?.parent?;
        }
        Some(tag)
    }

    /// The area that a text can be selected with. In one with a list, that's only for its rows.
    fn selection_area(&self, mut tag: i32) -> Option<i32> {
        let area = self.area_around(tag)?;
        while self.role(area) == SelectionRole::List && self.row_index(tag).is_none() {
            tag = self.views[&tag].parent.filter(|_| tag != area)?;
        }
        Some(area)
    }

    fn role(&self, tag: i32) -> SelectionRole {
        let data = self.views.get(&tag).and_then(|view| view.data.as_ref());
        data.map_or(SelectionRole::None, |data| data.selection_role)
    }

    /// Where the row of a list is, if a view is one that's in the data.
    fn row_index(&self, tag: i32) -> Option<i32> {
        if self.role(tag) != SelectionRole::Row {
            return None;
        }
        let rows = &self.views[&tag].data.as_ref()?.selection_rows;
        let index = rows.first()?.index;
        (index >= 0).then_some(index)
    }

    /// A text in an area with nothing selected yet, and the other texts there if it has a list.
    fn part_in(&self, area: Option<i32>, tag: i32) -> Option<(Part, Vec<Place>)> {
        let list = area.filter(|area| self.role(*area) == SelectionRole::List);
        let Some(list) = list else {
            return Some((Part::new(tag, self.text(tag)?), Vec::new()));
        };
        let places = self.places(list);
        let place = places.iter().find(|place| place.tag == tag)?;
        Some((self.part(place)?, places))
    }

    fn part(&self, place: &Place) -> Option<Part> {
        let mut part = Part::new(place.tag, self.text(place.tag)?);
        if let Some(row) = &place.row {
            part.row = Some(Row {
                id: Some(self.row_id(row).to_owned()),
                index: row.index,
                nth: row.nth,
                texts: Vec::new(),
            });
        }
        Some(part)
    }

    fn row_id(&self, row: &RowPlace) -> &str {
        let (_, data) = self.mounted(row.tag);
        &data.selection_rows[0].id
    }

    fn text(&self, tag: i32) -> Option<&Text> {
        self.views.get(&tag)?.text.as_ref()
    }

    /// Where a point in the window is for a text. In a selection area, all of the text is
    /// before what's below it.
    fn spot(&self, tag: i32, area: Option<i32>, position: Point) -> Spot {
        let Some(text) = self.text(tag).filter(|text| text.can_select()) else {
            return Spot::Start;
        };
        let point = self.to_window(tag).inverse() * position - text.origin;
        if area.is_some() && point.y < 0.0 {
            Spot::Start
        } else if area.is_some() && point.y > text.layout.height().into() {
            Spot::End
        } else {
            Spot::At(point)
        }
    }

    /// Selects from where a selection started to a point in the window. `press` is for when
    /// that was pressed, instead of dragged to.
    fn extend_selection(&self, last: Selection, position: Point, press: bool) -> Selection {
        let area = last.area;
        let places = area.map(|area| self.places(area)).unwrap_or_default();
        let place = nearest(&places, position).map(|index| &places[index]);
        let Some(tag) = place.map(|place| place.tag).or(last.anchor().tag) else {
            // No row of the list is mounted now.
            return last;
        };
        let spot = self.spot(tag, area, position);
        let to = place.and_then(|place| self.part(place));
        self.select_between(last, &places, to, |editor| {
            if press {
                editor.press_extending(spot);
            } else {
                editor.drag(spot);
            }
        })
    }

    /// Selects from where a selection started to another text, or in the same one. `extend`
    /// does it in the text where it ends.
    fn select_between(
        &self,
        mut last: Selection,
        places: &[Place],
        to: Option<Part>,
        extend: impl FnOnce(&mut Editor),
    ) -> Selection {
        let index = if last.is_backwards { last.last() } else { 0 };
        let mut anchor = last.parts.swap_remove(index);
        last.is_backwards = false;
        let start = anchor.order(places);
        let Some(mut focus) = to.filter(|to| to.order(places) != start) else {
            extend(&mut anchor.editor);
            last.parts = vec![anchor];
            self.remember_rows(&mut last, places);
            return last;
        };
        last.is_backwards = focus.order(places) < start;
        let (near, far) = if last.is_backwards {
            (Spot::End, Spot::Start)
        } else {
            (Spot::Start, Spot::End)
        };
        if last.unit == Unit::Character {
            anchor.editor.press_extending(far);
        } else {
            anchor.editor.drag(far);
        }
        focus.editor.press(near, last.unit);
        extend(&mut focus.editor);
        last.parts = vec![anchor, focus];
        if last.is_backwards {
            last.parts.reverse();
        }
        self.fill_selection(&mut last, places);
        self.remember_rows(&mut last, places);
        last
    }

    /// Moves the end of a selection as a key does, on to the next text of the area if it's at
    /// the edge of one.
    fn move_selection(&self, mut last: Selection, motion: Motion) -> Selection {
        let is_vertical = matches!(motion, Motion::Up | Motion::Down);
        let Part { tag, editor, .. } = last.focus();
        let Some(tag) = *tag else {
            // It isn't seen where it would go.
            return last;
        };
        let is_empty = editor.text().is_empty();
        let is_forward = editor.is_forward(motion);
        let to_end = matches!(motion, Motion::Start | Motion::End);
        let is_at_edge = editor.is_at_edge(motion);
        let column = last.column.filter(|_| is_vertical).or_else(|| {
            let text = self.text(tag).filter(|_| is_vertical && !is_empty)?;
            let cursor = editor.cursor_rect().origin() + text.origin;
            Some((self.to_window(tag) * cursor).x)
        });
        last.column = column;
        let places = last.area.filter(|_| to_end || is_at_edge);
        let places = places.map(|area| self.places(area)).unwrap_or_default();
        if to_end && last.list().is_some() {
            last.unit = Unit::Character;
            let end = Part::past_rows(motion == Motion::End);
            return self.select_between(last, &places, Some(end), |_| {});
        }
        let at = places.iter().position(|place| place.tag == tag);
        let next = at.and_then(|at| match motion {
            Motion::LineStart | Motion::LineEnd => None,
            Motion::Start => Some(0),
            Motion::End => Some(places.len() - 1),
            Motion::Up | Motion::Down => next_row(
                &places,
                at,
                is_forward,
                column.unwrap_or(places[at].area.x0),
            ),
            _ if is_forward => Some(at + 1).filter(|next| *next < places.len()),
            _ => at.checked_sub(1),
        });
        let Some(next) = next else {
            if !is_empty {
                last.focus_mut().editor.move_by(motion, true);
            }
            return last;
        };
        last.unit = Unit::Character;
        let tag = places[next].tag;
        let from_window = self.to_window(tag).inverse();
        let origin = self.text(tag).map(|text| text.origin).unwrap_or_default();
        let to = self.part(&places[next]);
        self.select_between(last, &places, to, |editor| {
            // Where a text starts, coming from the one before.
            let spot = if is_forward != to_end {
                Spot::Start
            } else {
                Spot::End
            };
            editor.press_extending(spot);
            if let Some(column) = column {
                let column = from_window * Point::new(column, places[next].area.y0) - origin;
                editor.extend_to_line(!is_forward, column.x);
            }
            let by_word = matches!(motion, Motion::WordLeft | Motion::WordRight);
            if by_word && !editor.text().is_empty() {
                editor.move_by(motion, true);
            }
        })
    }

    /// Selects all that's between the first text of a selection and the last. Returns false
    /// if they aren't in this order any more.
    fn fill_selection(&self, selection: &mut Selection, places: &[Place]) -> bool {
        let (first, last) = selection.edges();
        let ends = first.order(places).zip(last.order(places));
        let Some((first, last)) = ends.filter(|(first, last)| first < last) else {
            return false;
        };
        let between = places.iter().enumerate().filter(|place| {
            let order = order(*place);
            first < order && order < last
        });
        let between = between.filter_map(|(_, place)| {
            let mut part = self.part(place)?;
            part.editor.select_all();
            Some(part)
        });
        let end = selection.last();
        selection.parts.splice(1..end, between);
        true
    }

    /// Keeps all texts of the rows a selection ends in, for when they aren't mounted any more.
    fn remember_rows(&self, selection: &mut Selection, places: &[Place]) {
        let last = selection.last();
        for (index, part) in selection.parts.iter_mut().enumerate() {
            let is_end = index == 0 || index == last;
            let Some(row) = part.row.as_mut().filter(|_| is_end && part.tag.is_some()) else {
                continue;
            };
            let is_in_row = |place: &&Place| {
                let other = place.row.as_ref();
                other.is_some_and(|other| other.index == row.index)
            };
            let texts = places.iter().filter(is_in_row).filter_map(|place| {
                let text = self.text(place.tag)?.layout.text();
                Some((place.area, text.to_owned()))
            });
            row.texts = texts.collect();
        }
    }

    /// Finds the rows that a selection in a list ends in, after they may have moved to other
    /// views or places. Returns false if one doesn't have what was selected any more.
    fn follow_rows(&self, selection: &mut Selection, places: &[Place]) -> bool {
        let Some(list) = selection.list() else {
            return false;
        };
        let end = selection.last();
        if end > 0 {
            selection.parts.drain(1..end);
        }
        let mut is_known = true;
        for part in &mut selection.parts {
            let Some((id, row)) = part
                .row
                .as_mut()
                .and_then(|row| Some((row.id.clone()?, row)))
            else {
                continue;
            };
            let nth = row.nth;
            let mut mounted = places
                .iter()
                .filter_map(|place| Some((place.tag, place.row.as_ref()?)))
                .filter(|(_, place)| self.row_id(place) == id)
                .peekable();
            if mounted.peek().is_some() {
                let Some((tag, place)) = mounted.find(|(_, place)| place.nth == nth) else {
                    return false;
                };
                row.index = place.index;
                part.tag = Some(tag);
                if !self.text(tag).is_some_and(|text| part.follow(text)) {
                    return false;
                }
                continue;
            }
            part.tag = None;
            let (_, data) = self.mounted(list);
            match data.selection_rows.iter().find(|told| told.id == id) {
                Some(told) if told.index < 0 => return false,
                Some(told) => row.index = told.index,
                // The app hasn't said yet.
                None => is_known = false,
            }
        }
        self.remember_rows(selection, places);
        selection.parts.len() == 1 || self.fill_selection(selection, places) || !is_known
    }

    /// The list and the rows that a selection ends in, when others than before aren't mounted.
    /// The app has to be told, so that it says where they are.
    pub fn take_unmounted_rows(&mut self) -> Option<(i32, Vec<String>)> {
        let selection = self.selection.as_mut()?;
        let list = selection.list()?;
        let (first, last) = selection.edges();
        let ends = [first, last].into_iter().filter(|part| part.tag.is_none());
        let mut ids: Vec<_> = ends
            .filter_map(|part| part.row.as_ref()?.id.clone())
            .collect();
        ids.dedup();
        if ids == selection.unmounted {
            return None;
        }
        selection.unmounted.clone_from(&ids);
        (!ids.is_empty()).then_some((list, ids))
    }

    /// The texts in an area that can be selected, as they're read.
    fn places(&self, area: i32) -> Vec<Place> {
        let everywhere = f64::INFINITY;
        let everywhere = Rect::new(-everywhere, -everywhere, everywhere, everywhere);
        let mut places = self.places_in(area, self.to_window(area), everywhere);
        if self.role(area) == SelectionRole::List {
            // Rows that stick aren't where they're read.
            places.retain(|place| place.row.is_some());
            places.sort_by_key(|place| order((0, place)));
            places.dedup_by_key(|place| order((0, place)));
        } else {
            for place in &mut places {
                place.row = None;
            }
        }
        places
    }

    /// `to_window` is from the view's coordinates. `reach` is what isn't cut off in the window,
    /// or can be scrolled to: lists keep rows that they don't use somewhere else.
    fn places_in(&self, tag: i32, to_window: Affine, reach: Rect) -> Vec<Place> {
        let (view, data) = self.mounted(tag);
        if view.text.as_ref().is_some_and(|text| text.selectable) {
            let area = to_window.transform_rect_bbox(size(data).to_rect());
            // Empty text can have no width.
            let is_reached = area.y0 < reach.y1
                && reach.y0 < area.y1
                && area.x0 <= reach.x1
                && reach.x0 <= area.x1;
            let place = is_reached.then_some(Place {
                tag,
                area,
                row: None,
            });
            return place.into_iter().collect();
        }
        let reach = if data.clips {
            let range = self.scroll_range(tag).unwrap_or_default();
            let content = (size(data) + range.to_size()).to_rect() - view.scroll;
            reach.intersect(to_window.transform_rect_bbox(content))
        } else {
            reach
        };
        let to_window = to_window * Affine::translate(-view.scroll);
        let children = view.children.iter().filter_map(|child| {
            let (_, data) = self.mounted(*child);
            let placement = placement(data);
            if data.hidden || placement.determinant() == 0.0 {
                return None;
            }
            let places = self.places_in(*child, to_window * placement, reach);
            let areas = places.iter().map(|place| place.area);
            Some((areas.reduce(|a, b| a.union(b))?, places))
        });
        let mut places: Vec<_> = in_rows(children.collect()).into_iter().flatten().collect();
        if let Some(index) = self.row_index(tag) {
            for (nth, place) in places.iter_mut().enumerate() {
                place.row = Some(RowPlace { tag, index, nth });
            }
        }
        places
    }

    /// Whether a view was pressed last, and that selects text.
    pub fn is_selecting(&self, pressed: i32) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|selection| selection.pressed == pressed)
    }

    /// Whether it's text that was pressed last, and nothing else since.
    pub fn is_text_pressed(&self, pressed: i32) -> bool {
        self.is_selecting(pressed) && self.text(pressed).is_some_and(Text::can_select)
    }

    /// Whether a point in a view is on what's selected in it.
    pub(super) fn is_text_selected_at(&self, tag: i32, point: Point) -> bool {
        let Some((text, editor)) = self.text(tag).zip(self.selection_in(tag)) else {
            return false;
        };
        let areas = editor.selection_rects();
        areas.iter().any(|area| area.contains(point - text.origin))
    }

    pub(super) fn selection_menu(&self) -> Option<(i32, Offer)> {
        let offer = Offer {
            cuts: false,
            pastes: false,
            copies: self.text_selected().is_some() || self.selected_rows().is_some(),
            selects: true,
        };
        let selection = self.selection.as_ref()?;
        Some((selection.area.or(selection.anchor().tag)?, offer))
    }

    /// Selects while the mouse is held. `window` is its size.
    pub fn drag_selection(&mut self, position: Point, window: Size) {
        if let Some(selection) = self.selection.take() {
            let (position, _) = self.edges(&selection, position, window);
            self.selection = Some(self.extend_selection(selection, position, false));
        }
    }

    /// Scrolls while the mouse selects and is held past the edge of a view that can go on.
    /// Has to be called for each frame. Returns whether there's more to scroll.
    pub fn scroll_selection(&mut self, position: Point, window: Size, now: Instant) -> bool {
        let last = self.scrolling.selected.take();
        let Some(selection) = &self.selection else {
            return false;
        };
        let (_, past) = self.edges(selection, position, window);
        if past.is_empty() {
            return false;
        }
        let (start, last) = last.unwrap_or((now, now));
        self.scrolling.selected = Some((start, now));
        let held = now.saturating_duration_since(start).as_secs_f64();
        let passed = now.saturating_duration_since(last);
        let passed = passed.min(LONGEST_FRAME).as_secs_f64();
        for (tag, distance) in past {
            let speed = |distance: f64| {
                let speed = MIN_SPEED + distance.abs() * SPEED_PER_PIXEL + held * SPEED_PER_SECOND;
                let speed = speed.min(MAX_SPEED);
                if distance == 0.0 {
                    0.0
                } else {
                    speed.copysign(distance)
                }
            };
            let delta = Vec2::new(speed(distance.x), speed(distance.y)) * passed;
            if let Some(from) = self.position(tag) {
                self.scroll_to(tag, from + delta);
                self.bars.show(tag);
            }
        }
        true
    }

    /// The views around what's selected that can scroll towards a point outside of them, and how far
    /// that is from each in its own coordinates. Also gives the closest point that's shown, as
    /// what they hide isn't selected yet.
    fn edges(
        &self,
        selection: &Selection,
        mut position: Point,
        window: Size,
    ) -> (Point, Vec<(i32, Vec2)>) {
        let mut past = Vec::new();
        let any = || Some(self.places(selection.area?).first()?.tag);
        let [anchor, focus] = selection.ends();
        let Some(mut tag) = anchor.or(focus).or_else(any) else {
            return (position, past);
        };
        // The mouse may not get out of a window that fills the screen.
        let window = window.to_rect().inset(-1.0);
        while let Some(parent) = self.views.get(&tag).and_then(|view| view.parent) {
            tag = parent;
            let Some(data) = &self.views[&tag].data else {
                break;
            };
            let Some((at, range)) = self.position(tag).zip(self.scroll_range(tag)) else {
                continue;
            };
            let to_window = self.to_window(tag);
            if !data.scrolling.enabled || range == Vec2::ZERO || to_window.determinant() == 0.0 {
                continue;
            }
            let from_window = to_window.inverse();
            let shown = size(data).to_rect();
            let shown = shown.intersect(from_window.transform_rect_bbox(window));
            let point = from_window * position;
            let (x, past_x) = keep_within(point.x, (shown.x0, shown.x1), at.x, range.x);
            let (y, past_y) = keep_within(point.y, (shown.y0, shown.y1), at.y, range.y);
            let distance = Vec2::new(past_x, past_y);
            if distance != Vec2::ZERO {
                position = to_window * Point::new(x, y);
                past.push((tag, distance));
            }
        }
        (position, past)
    }

    /// Selects in a text as `select` does, which returns false if it can't.
    pub(super) fn select_in_text(&mut self, tag: i32, select: impl FnOnce(&mut Editor) -> bool) {
        if !self.text(tag).is_some_and(Text::can_select) {
            return;
        }
        let area = self.selection_area(tag);
        let Some((mut part, places)) = self.part_in(area, tag) else {
            return;
        };
        if select(&mut part.editor) {
            let mut selection = Selection::new(tag, area, part, Unit::Character);
            self.remember_rows(&mut selection, &places);
            self.selection = Some(selection);
            self.show_selection();
        }
    }

    /// Changes what's selected like a key does in a `TextInput`. Returns false if the key
    /// does something else.
    pub fn select_with_key(&mut self, edit: &Edit) -> bool {
        let Some(mut selection) = self.selection.take() else {
            return false;
        };
        match edit {
            Edit::SelectAll => {
                self.select_all_texts(&mut selection);
                self.selection = Some(selection);
                true
            }
            Edit::Move {
                motion,
                extend: true,
            } => {
                self.selection = Some(self.move_selection(selection, *motion));
                self.show_selection();
                true
            }
            _ => {
                self.selection = Some(selection);
                false
            }
        }
    }

    /// Selects everything in the selection area, or else in the text.
    fn select_all_texts(&self, selection: &mut Selection) {
        selection.unit = Unit::Character;
        selection.column = None;
        let places = selection.area.map(|area| self.places(area));
        let places = places.unwrap_or_default();
        if selection.list().is_some() {
            selection.is_backwards = false;
            selection.parts = vec![Part::past_rows(false), Part::past_rows(true)];
            self.fill_selection(selection, &places);
            return;
        }
        let mut all: Vec<_> = places.iter().filter_map(|place| self.part(place)).collect();
        for part in &mut all {
            part.editor.select_all();
        }
        if all.is_empty() {
            selection.focus_mut().editor.select_all();
        } else {
            selection.parts = all;
            selection.is_backwards = false;
        }
    }

    /// What's selected in a text.
    pub(super) fn selection_in(&self, tag: i32) -> Option<&Editor> {
        let mut parts = self.selection.as_ref()?.parts.iter();
        let part = parts.find(|part| part.tag == Some(tag))?;
        Some(&part.editor)
    }

    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    /// There's none if the app has to be asked for it, with [`ViewTree::selected_rows`].
    pub(super) fn text_selected(&self) -> Option<String> {
        let selection = self.selection.as_ref()?;
        let text = if selection.list().is_none() {
            join(selection.parts.iter().filter_map(|part| {
                let tag = part.tag?;
                let (_, data) = self.mounted(tag);
                let area = size(data).to_rect();
                let area = self.to_window(tag).transform_rect_bbox(area);
                Some((area, part.editor.selected_text()))
            }))
        } else if selection.distant_rows().is_some() {
            return None;
        } else {
            let (first, last) = selection.edges();
            if first.order(&[])?.0 == last.order(&[])?.0 {
                row_text(Some(first), Some(last))
            } else {
                [row_text(Some(first), None), row_text(None, Some(last))].join("\n")
            }
        };
        (!text.is_empty()).then_some(text)
    }

    /// What's selected in a list and that list, if there can be rows in between that only the
    /// app knows.
    pub fn selected_rows(&self) -> Option<(i32, SelectedRows)> {
        let selection = self.selection.as_ref()?;
        let (first, last) = selection.distant_rows()?;
        let (start, end) = selection.edges();
        let rows = SelectedRows {
            from_start: first.id.is_none(),
            first: first.id.clone().unwrap_or_default(),
            before: row_text(Some(start), None),
            to_end: last.id.is_none(),
            last: last.id.clone().unwrap_or_default(),
            after: row_text(None, Some(end)),
        };
        Some((selection.area?, rows))
    }

    /// Has to be called after a transaction.
    pub(super) fn check_selection(&mut self) {
        let Some(mut selection) = self.selection.take() else {
            return;
        };
        if let Some(list) = selection.list() {
            let is_kept = self.role(list) == SelectionRole::List
                && self.is_shown(list)
                && self.follow_rows(&mut selection, &self.places(list));
            self.selection = is_kept.then_some(selection);
            return;
        }
        let ends = selection.ends().map(Option::unwrap_or_default);
        if !ends.iter().all(|tag| self.is_shown(*tag)) {
            return;
        }
        selection.area = self.selection_area(ends[0]);
        if (selection.area).is_some_and(|area| self.role(area) == SelectionRole::List) {
            // It wasn't one before.
            return;
        }
        // There can be others between them now.
        let is_kept = selection.parts.len() == 1
            || selection.area.is_some_and(|area| {
                let places = self.places(area);
                self.fill_selection(&mut selection, &places)
            });
        self.selection = is_kept.then_some(selection);
    }

    /// Has to be called when a text has another layout.
    pub(super) fn update_selection(&mut self, tag: i32) {
        // The view can be for another row now, which is found out after the transaction.
        let is_in_text = |selection: &mut Selection| selection.list().is_none();
        let Some(mut selection) = self.selection.take_if(is_in_text) else {
            return;
        };
        // Those in between are looked up again after the transaction.
        let is_end = selection.ends().contains(&Some(tag));
        let part = selection
            .parts
            .iter_mut()
            .find(|part| part.tag == Some(tag));
        let is_kept = match (part.filter(|_| is_end), self.text(tag)) {
            (Some(part), Some(text)) => part.follow(text),
            _ => true,
        };
        self.selection = is_kept.then_some(selection);
    }

    pub(super) fn highlight(&self, tag: i32, text: &Text) -> Option<Highlight> {
        let editor = self.selection_in(tag)?;
        // Blank space at the end of a line can reach out of the text.
        let width = f64::from(text.layout.width());
        let space = Rect::new(0.0, f64::MIN, width, f64::MAX);
        let areas = editor.selection_rects().into_iter();
        Some(Highlight {
            areas: areas.map(|area| area.intersect(space)).collect(),
            color: colors::selection(text.selection_color),
        })
    }

    /// What shows that the line break after an empty text is selected.
    pub(super) fn line_break_highlight(&self, tag: i32) -> Option<(Rect, Color)> {
        let text = self.text(tag).filter(|text| !text.can_select())?;
        let (_, others) = self.selection.as_ref()?.parts.split_last()?;
        if !others.iter().any(|part| part.tag == Some(tag)) {
            return None;
        }
        let (_, data) = self.mounted(tag);
        let Size { width, height } = text.size;
        let end = (height * LINE_BREAK_WIDTH).min(MAX_LINE_BREAK_WIDTH);
        let start = if data.scrolling.is_mirrored {
            width - end
        } else {
            0.0
        };
        let area = Rect::new(start, 0.0, start + end, height) + text.origin;
        Some((area, colors::selection(text.selection_color)))
    }

    /// Scrolls to the end that moves.
    fn show_selection(&mut self) {
        let Some(Part {
            tag: Some(tag),
            editor,
            ..
        }) = self.selection.as_ref().map(Selection::focus)
        else {
            return;
        };
        if let Some(text) = self.text(*tag) {
            // Empty text has no place for a cursor.
            let end = if editor.text().is_empty() {
                Rect::ZERO
            } else {
                editor.cursor_rect()
            };
            let (tag, end) = (*tag, end + text.origin);
            self.scroll_into_view(tag, end);
        }
    }
}

/// What's selected in the row of a list, from a text of it or its start, up to another one or
/// its end.
fn row_text(first: Option<&Part>, last: Option<&Part>) -> String {
    let Some(row) = first.or(last).and_then(|part| part.row.as_ref()) else {
        return String::new();
    };
    let nth = |part: &Part| part.row.as_ref().map(|row| row.nth);
    let start = first.and_then(nth).unwrap_or_default();
    let end = last.and_then(nth).unwrap_or(usize::MAX);
    let texts = row.texts.iter().enumerate();
    let texts = texts.filter(|(index, _)| (start..=end).contains(index));
    join(texts.map(|(index, (area, text))| {
        let mut ends = first.into_iter().chain(last);
        let end = ends.find(|part| nth(part) == Some(index));
        (
            *area,
            end.map_or(text.as_str(), |end| end.editor.selected_text()),
        )
    }))
}

/// Puts texts together that cover these areas.
fn join<'a>(texts: impl Iterator<Item = (Rect, &'a str)>) -> String {
    let mut all = String::new();
    let mut last: Option<Rect> = None;
    for (area, text) in texts {
        if let Some(last) = last {
            let is_beside = area.y0 < last.y1 - OVERLAP && last.y0 < area.y1 - OVERLAP;
            all.push(if is_beside { '\t' } else { '\n' });
        }
        last = Some(area);
        all.extend(text.split(VIEW));
    }
    all
}

/// The closest place to a point along an axis that's shown, and how far it is past that. It
/// can be anywhere if the view doesn't scroll further that way.
fn keep_within(point: f64, (start, end): (f64, f64), at: f64, range: f64) -> (f64, f64) {
    if point < start && at > 0.0 {
        (start, point - start)
    } else if point > end && at < range {
        (end, point - end)
    } else {
        (point, 0.0)
    }
}

/// The place under or over another one that's closest to a column.
fn next_row(places: &[Place], at: usize, is_below: bool, column: f64) -> Option<usize> {
    let from = places[at].area;
    let is_there = |area: Rect| {
        if is_below {
            area.y0 >= from.y1 - OVERLAP
        } else {
            area.y1 <= from.y0 + OVERLAP
        }
    };
    let edge = if is_below { from.y1 } else { from.y0 };
    let others = places.iter().enumerate();
    let others = others.filter(|(index, place)| *index != at && is_there(place.area));
    closest(others, Point::new(column, edge))
}

/// The one that's closest to a point, first by height.
fn nearest(places: &[Place], point: Point) -> Option<usize> {
    closest(places.iter().enumerate(), point)
}

fn closest<'a>(places: impl Iterator<Item = (usize, &'a Place)>, point: Point) -> Option<usize> {
    let distance = |place: &Place| {
        let Rect { x0, y0, x1, y1 } = place.area;
        let outside = |from: f64, to: f64, at: f64| (from - at).max(at - to).max(0.0);
        (outside(y0, y1, point.y), outside(x0, x1, point.x))
    };
    let distances = places.map(|(index, place)| (index, distance(place)));
    let first = distances.min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    first.map(|(index, _)| index)
}

/// Sorts what's one below the other from top to bottom. What's side by side stays in the order
/// it's in.
fn in_rows<T>(items: Vec<(Rect, T)>) -> Vec<T> {
    let mut items: Vec<_> = items.into_iter().enumerate().collect();
    items.sort_by(|(_, (a, _)), (_, (b, _))| a.y0.total_cmp(&b.y0));
    let (mut row, mut bottom) = (0, f64::NEG_INFINITY);
    let mut placed: Vec<_> = items
        .into_iter()
        .map(|(index, (area, item))| {
            if area.y0 >= bottom - OVERLAP {
                row += 1;
            }
            bottom = bottom.max(area.y1);
            ((row, index), item)
        })
        .collect();
    placed.sort_by_key(|(place, _)| *place);
    placed.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use thinpane_runtime::{MountOperation, ROOT_TAG, SelectionRow};

    use super::super::tests::{data, insert, set_text, view};
    use super::*;

    const AREA: i32 = 2;
    const WINDOW: Size = Size::new(200.0, 1000.0);

    /// An area with a text in each row. They're 20 tall, and in the tree from the last to the
    /// first.
    fn rows(texts: &[(i32, &str)]) -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut area = view(0.0, 0.0, 100.0, 200.0);
        area.selection_role = SelectionRole::Area;
        insert(&mut tree, AREA, ROOT_TAG, 0, area);
        for (index, (tag, text)) in texts.iter().enumerate() {
            add_row(&mut tree, *tag, index as f32 * 20.0, text);
        }
        tree
    }

    fn add_row(tree: &mut ViewTree, tag: i32, y: f32, text: &str) {
        insert(tree, tag, AREA, 0, view(0.0, y, 100.0, 20.0));
        set_text(tree, tag, text);
    }

    fn select(tree: &mut ViewTree, from: (f64, f64), to: (f64, f64)) -> Option<String> {
        let from = Point::from(from);
        tree.press_selection(tree.hit_test(from), from, Unit::Character, false);
        tree.drag_selection(to.into(), WINDOW);
        tree.selected_text()
    }

    #[test]
    fn goes_from_top_to_bottom() {
        let mut tree = rows(&[(4, "one"), (6, ""), (8, "three")]);
        let all = "one\n\nthree";
        assert_eq!(select(&mut tree, (0.0, 10.0), (99.0, 50.0)).unwrap(), all);
        assert_eq!(select(&mut tree, (99.0, 50.0), (0.0, 10.0)).unwrap(), all);
        // Under all of them, and starting there.
        assert_eq!(select(&mut tree, (0.0, 10.0), (0.0, 500.0)).unwrap(), all);
        assert_eq!(select(&mut tree, (50.0, 150.0), (0.0, 10.0)).unwrap(), all);
        // Back in the first one, only that is selected.
        tree.press_selection(tree.hit_test(Point::ZERO), Point::ZERO, Unit::Word, false);
        tree.drag_selection(Point::new(99.0, 50.0), WINDOW);
        tree.drag_selection(Point::new(0.0, 10.0), WINDOW);
        assert_eq!(tree.selected_text().unwrap(), "one");
    }

    #[test]
    fn follows_what_changes() {
        let mut tree = rows(&[(4, "one"), (6, "two"), (8, "three")]);
        select(&mut tree, (0.0, 10.0), (99.0, 50.0));
        // Something new in between, and more of the first one.
        data(&mut tree, 8).frame.y = 60.0;
        add_row(&mut tree, 10, 40.0, "new");
        tree.apply(vec![]);
        assert_eq!(tree.selected_text().unwrap(), "one\ntwo\nnew\nthree");
        data(&mut tree, 6).hidden = true;
        set_text(&mut tree, 4, "one and more");
        tree.update_selection(4);
        tree.apply(vec![]);
        assert_eq!(tree.selected_text().unwrap(), "one and more\nnew\nthree");
        // Without one of its ends, there's nothing left.
        tree.apply(vec![MountOperation::Remove {
            tag: 8,
            parent: AREA,
            index: 1,
        }]);
        assert_eq!(tree.selected_text(), None);
    }

    fn extend(tree: &mut ViewTree, motions: &[Motion]) -> String {
        for motion in motions {
            let edit = Edit::Move {
                motion: *motion,
                extend: true,
            };
            assert!(tree.select_with_key(&edit));
        }
        tree.selected_text().unwrap_or_default()
    }

    #[test]
    fn goes_on_with_keys() {
        let mut tree = rows(&[(4, "one two"), (6, ""), (8, "three four")]);
        // From the end of the first one.
        select(&mut tree, (99.0, 10.0), (99.0, 10.0));
        assert_eq!(extend(&mut tree, &[Motion::Right]), "\n");
        assert_eq!(extend(&mut tree, &[Motion::Right, Motion::Right]), "\n\nt");
        assert_eq!(extend(&mut tree, &[Motion::Left; 3]), "");
        assert_eq!(extend(&mut tree, &[Motion::Left; 3]), "two");
        assert_eq!(extend(&mut tree, &[Motion::End]), "\n\nthree four");
        assert_eq!(extend(&mut tree, &[Motion::Start]), "one two");
        assert_eq!(extend(&mut tree, &[Motion::Right; 7]), "");
        assert_eq!(extend(&mut tree, &[Motion::WordRight; 2]), "\n\nthree");
        assert_eq!(extend(&mut tree, &[Motion::WordLeft; 2]), "\n");

        // The column stays through a text without any.
        select(&mut tree, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(extend(&mut tree, &[Motion::Right; 3]), "one");
        let down = extend(&mut tree, &[Motion::Down; 2]);
        assert!(down.starts_with("one two\n\nthr"), "{down}");
        assert_eq!(extend(&mut tree, &[Motion::Up; 2]), "one");
        // In the last line there's only the end.
        assert_eq!(
            extend(&mut tree, &[Motion::Down; 3]),
            "one two\n\nthree four"
        );
    }

    #[test]
    fn goes_down_in_a_column() {
        let mut tree = rows(&[]);
        for (tag, x, y) in [
            (10, 50.0, 20.0),
            (8, 0.0, 20.0),
            (6, 50.0, 0.0),
            (4, 0.0, 0.0),
        ] {
            insert(&mut tree, tag, AREA, 0, view(x, y, 40.0, 20.0));
            set_text(&mut tree, tag, "ab");
        }
        select(&mut tree, (50.0, 10.0), (50.0, 10.0));
        assert_eq!(extend(&mut tree, &[Motion::Down]), "ab\nab\t");
    }

    #[test]
    fn scrolls_past_edges() {
        let mut tree = rows(&[(4, "one"), (6, "two"), (8, "three"), (10, "four")]);
        // Two of them are shown.
        let area = data(&mut tree, AREA);
        area.frame.height = 40.0;
        area.scrolling.range.y = 40.0;
        select(&mut tree, (0.0, 10.0), (99.0, 500.0));
        assert_eq!(tree.selected_text().unwrap(), "one\ntwo");
        let (past, start) = (Point::new(99.0, 500.0), Instant::now());
        let mut now = start;
        while tree.scroll_selection(past, WINDOW, now) {
            tree.drag_selection(past, WINDOW);
            now += Duration::from_millis(10);
        }
        assert!(now - start < Duration::from_millis(100));
        assert_eq!(tree.scroll_offset(AREA), Some(Vec2::new(0.0, 40.0)));
        tree.drag_selection(past, WINDOW);
        assert_eq!(tree.selected_text().unwrap(), "one\ntwo\nthree\nfour");
        // Inside, it stays where it is.
        assert!(!tree.scroll_selection(Point::new(0.0, 20.0), WINDOW, now));
        // The last pixel of the screen is enough.
        let window = Size::new(200.0, 40.0);
        tree.scroll_to(AREA, Vec2::ZERO);
        assert!(tree.scroll_selection(Point::new(0.0, 39.5), window, now));
    }

    #[test]
    fn scrolls_faster_while_held() {
        let mut tree = rows(&[(4, "one"), (6, "two"), (8, "three")]);
        let area = data(&mut tree, AREA);
        area.frame.height = 40.0;
        area.scrolling.range.y = 100_000.0;
        select(&mut tree, (0.0, 10.0), (0.0, 40.5));
        let start = Instant::now();
        let mut scroll_until = |from: u64, to: u64| {
            for time in (from..=to).step_by(10) {
                let now = start + Duration::from_millis(time);
                assert!(tree.scroll_selection(Point::new(0.0, 40.5), WINDOW, now));
            }
            tree.scroll_offset(AREA).unwrap().y
        };
        let first = scroll_until(0, 1000);
        assert!((380.0..450.0).contains(&first), "{first}");
        let all = scroll_until(1010, 6000);
        assert!((8000.0..9000.0).contains(&all), "{all}");
    }

    #[test]
    fn shows_line_breaks_of_empty_texts() {
        let mut tree = rows(&[(4, "one"), (6, ""), (8, "three")]);
        select(&mut tree, (0.0, 10.0), (99.0, 50.0));
        let (area, _) = tree.line_break_highlight(6).unwrap();
        assert_eq!(area, Rect::new(5.0, 6.0, 8.0, 18.0));
        data(&mut tree, 6).scrolling.is_mirrored = true;
        let (area, _) = tree.line_break_highlight(6).unwrap();
        assert_eq!(area, Rect::new(92.0, 6.0, 95.0, 18.0));
        assert_eq!(tree.line_break_highlight(4), None);
        // Nothing after it is selected.
        select(&mut tree, (0.0, 10.0), (99.0, 30.0));
        assert_eq!(tree.line_break_highlight(6), None);
    }

    #[test]
    fn keeps_columns_in_their_order() {
        let area = |x: f64, y0, y1| Rect::new(x, y0, x + 10.0, y1);
        let sorted = in_rows(vec![
            (area(0.0, 50.0, 60.0), "last"),
            (area(20.0, 0.0, 30.0), "left"),
            (area(0.0, 10.0, 50.2), "right"),
        ]);
        assert_eq!(sorted, ["left", "right", "last"]);
    }

    #[test]
    fn stays_in_one_text_without_an_area() {
        let mut tree = rows(&[(4, "one"), (6, "two")]);
        data(&mut tree, AREA).selection_role = SelectionRole::None;
        assert_eq!(select(&mut tree, (0.0, 10.0), (99.0, 30.0)).unwrap(), "one");
        assert_eq!(select(&mut tree, (50.0, 150.0), (0.0, 10.0)), None);
    }

    /// A list with rows that have two texts. They're 40 tall, with the last one first in the
    /// tree.
    fn list(rows: &[(i32, &str, i32)]) -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut list = view(0.0, 0.0, 100.0, 100.0);
        list.selection_role = SelectionRole::List;
        list.clips = true;
        insert(&mut tree, AREA, ROOT_TAG, 0, list);
        for (at, (tag, id, index)) in rows.iter().enumerate() {
            let mut row = view(0.0, at as f32 * 40.0, 100.0, 40.0);
            row.selection_role = SelectionRole::Row;
            row.selection_rows = vec![told(id, *index)];
            insert(&mut tree, *tag, AREA, 0, row);
            for (nth, name) in ["a", "b"].iter().enumerate() {
                let text = tag + 2 + nth as i32 * 2;
                let place = view(0.0, nth as f32 * 20.0, 100.0, 20.0);
                insert(&mut tree, text, *tag, 0, place);
                set_text(&mut tree, text, &format!("{id} {name}"));
            }
        }
        tree
    }

    fn told(id: &str, index: i32) -> SelectionRow {
        SelectionRow {
            id: id.to_owned(),
            index,
        }
    }

    /// Uses the view of a row for another one, as lists do.
    fn recycle(tree: &mut ViewTree, tag: i32, id: &str, index: i32) {
        data(tree, tag).selection_rows = vec![told(id, index)];
        for (text, name) in [(tag + 2, "a"), (tag + 4, "b")] {
            set_text(tree, text, &format!("{id} {name}"));
            tree.update_selection(text);
        }
    }

    #[test]
    fn follows_rows_of_lists() {
        let mut tree = list(&[(10, "x", 0), (20, "y", 1)]);
        // From the second text of the first row.
        assert_eq!(
            select(&mut tree, (0.0, 30.0), (99.0, 50.0)).unwrap(),
            "x b\ny a"
        );
        assert_eq!(tree.take_unmounted_rows(), None);

        // That view is for the last row now.
        recycle(&mut tree, 10, "z", 2);
        data(&mut tree, 10).frame.y = 80.0;
        tree.apply(vec![]);
        assert_eq!(tree.take_unmounted_rows(), Some((AREA, vec!["x".into()])));
        assert_eq!(tree.take_unmounted_rows(), None);
        tree.drag_selection(Point::new(99.0, 90.0), WINDOW);
        assert_eq!(tree.selected_text(), None);
        let (list, rows) = tree.selected_rows().unwrap();
        assert_eq!((list, rows.from_start, rows.to_end), (AREA, false, false));
        assert_eq!((&*rows.first, &*rows.before), ("x", "x b"));
        assert_eq!((&*rows.last, &*rows.after), ("z", "z a"));
        assert_eq!(tree.selection_in(22).unwrap().selected_text(), "y a");
        assert_eq!(tree.selection_in(24).unwrap().selected_text(), "y b");

        // Ten rows are added before all of them.
        data(&mut tree, AREA).selection_rows = vec![told("x", 10)];
        data(&mut tree, 20).selection_rows = vec![told("y", 11)];
        data(&mut tree, 10).selection_rows = vec![told("z", 12)];
        tree.apply(vec![]);
        assert_eq!(tree.selected_rows().unwrap().1, rows);

        // It comes back in the other view.
        recycle(&mut tree, 20, "x", 10);
        tree.apply(vec![]);
        assert!(tree.selection_in(22).is_none());
        assert_eq!(tree.selection_in(24).unwrap().selected_text(), "x b");

        // The app doesn't have it any more.
        recycle(&mut tree, 20, "y", 0);
        data(&mut tree, 10).selection_rows = vec![told("z", 1)];
        data(&mut tree, AREA).selection_rows = vec![told("x", -1)];
        tree.apply(vec![]);
        assert!(!tree.has_selection());
    }

    #[test]
    fn selects_all_of_lists() {
        let mut tree = list(&[(10, "x", 5), (20, "y", 6)]);
        // A row that isn't used is somewhere else.
        insert(&mut tree, 30, AREA, 0, {
            let mut row = view(0.0, -9999.0, 100.0, 40.0);
            row.selection_role = SelectionRole::Row;
            row.selection_rows = vec![told("w", 4)];
            row
        });
        insert(&mut tree, 32, 30, 0, view(0.0, 0.0, 100.0, 20.0));
        set_text(&mut tree, 32, "w");
        select(&mut tree, (0.0, 10.0), (0.0, 10.0));
        assert_eq!(extend(&mut tree, &[Motion::Left]), "");
        assert!(tree.select_with_key(&Edit::SelectAll));
        let (_, rows) = tree.selected_rows().unwrap();
        assert!(rows.from_start && rows.to_end);
        assert_eq!(tree.selection_in(24).unwrap().selected_text(), "y b");
        assert!(tree.selection_in(32).is_none());

        // To both ends from a text.
        select(&mut tree, (0.0, 30.0), (0.0, 30.0));
        extend(&mut tree, &[Motion::End]);
        let (_, rows) = tree.selected_rows().unwrap();
        assert_eq!((rows.from_start, rows.to_end), (false, true));
        assert_eq!((&*rows.first, &*rows.before), ("x", "x b"));
    }
}
