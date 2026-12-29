//! What's selected in a `Text` that allows it, or in several that are in a selection area.

use std::time::{Duration, Instant};

use kurbo::{Affine, Point, Rect, Size, Vec2};
use text::{Editor, Highlight, Motion, Spot, Unit};

use super::{Target, Text, ViewTree, placement, size};
use crate::{colors, keys::Edit, menu::Offer};

/// What views in text are, which can't be copied as text.
const VIEW: char = '\u{fffc}';

/// By how much views can overlap and still be one below the other, for rounding errors.
const OVERLAP: f64 = 0.5;

/// How fast a view scrolls while the mouse is held past its edge, in logical pixels a second:
/// at least, more for each pixel that it's away, and at most.
const MIN_SPEED: f64 = 200.0;
const SPEED_PER_PIXEL: f64 = 15.0;
const MAX_SPEED: f64 = 4000.0;

/// It doesn't jump after a frame that took longer.
const LONGEST_FRAME: Duration = Duration::from_millis(50);

pub struct Selection {
    /// The view that was pressed, which can be next to the texts.
    pressed: i32,
    /// The view whose texts can be selected together, if there's one.
    area: Option<i32>,
    /// The texts from the first to the last one, as they're read. There's always one.
    parts: Vec<Part>,
    /// Whether it started in the last one.
    is_backwards: bool,
    unit: Unit,
    /// Where in the window the cursor was before keys moved it up or down.
    column: Option<f64>,
}

/// What's selected in one text.
struct Part {
    /// The view with the text.
    tag: i32,
    /// Nothing is ever typed in it.
    editor: Editor,
}

/// A text that can be selected, and what its view covers in the window.
struct Place {
    tag: i32,
    area: Rect,
}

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
        }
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

    fn ends(&self) -> [i32; 2] {
        [self.anchor().tag, self.focus().tag]
    }
}

impl Part {
    fn new(tag: i32, text: &Text) -> Self {
        let mut editor = Editor::new(text.layout.text().to_owned(), false);
        editor.set_layout(text.layout.clone());
        Self { tag, editor }
    }

    fn whole(tag: i32, text: &Text) -> Self {
        let mut part = Self::new(tag, text);
        part.editor.select_all();
        part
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
            None => last.anchor().tag == tag,
        };
        self.selection = if let Some(mut last) = last.filter(|last| extend && is_same(last)) {
            last.pressed = target.tag;
            last.unit = Unit::Character;
            Some(self.extend_selection(last, position, true))
        } else {
            self.text(tag).map(|text| {
                let mut part = Part::new(tag, text);
                part.editor.press(self.spot(tag, area, position), unit);
                Selection::new(target.tag, area, part, unit)
            })
        };
    }

    /// The text to select in when a view is pressed, and the selection area it's in. Next to
    /// text in one, it's the closest.
    fn find_text(&self, pressed: i32, position: Point) -> Option<(i32, Option<i32>)> {
        let area = self.selection_area(pressed);
        if self.text(pressed).is_some_and(Text::can_select) {
            return Some((pressed, area));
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
    fn selection_area(&self, mut tag: i32) -> Option<i32> {
        loop {
            let view = self.views.get(&tag)?;
            if view.data.as_ref().is_some_and(|data| data.selection_area) {
                return Some(tag);
            }
            tag = view.parent?;
        }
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
        let anchor = last.anchor().tag;
        let start = places.iter().position(|place| place.tag == anchor);
        let (start, end) = start.zip(nearest(&places, position)).unwrap_or_default();
        let tag = places.get(end).filter(|_| start != end);
        let spot = self.spot(tag.map_or(anchor, |place| place.tag), area, position);
        self.select_between(last, &places, (start, end), |editor| {
            if press {
                editor.press_extending(spot);
            } else {
                editor.drag(spot);
            }
        })
    }

    /// Selects from where a selection started, which is in the first of two places, to the
    /// second. `extend` does it in the text there.
    fn select_between(
        &self,
        last: Selection,
        places: &[Place],
        (start, end): (usize, usize),
        extend: impl FnOnce(&mut Editor),
    ) -> Selection {
        let index = if last.is_backwards { last.last() } else { 0 };
        let Selection {
            pressed,
            area,
            mut parts,
            unit,
            column,
            ..
        } = last;
        let mut anchor = parts.swap_remove(index);
        let other = places.get(end).filter(|_| start != end);
        let other = other.and_then(|place| Some(Part::new(place.tag, self.text(place.tag)?)));
        let Some(mut focus) = other else {
            extend(&mut anchor.editor);
            return Selection {
                column,
                ..Selection::new(pressed, area, anchor, unit)
            };
        };
        let is_backwards = end < start;
        let (near, far) = if is_backwards {
            (Spot::End, Spot::Start)
        } else {
            (Spot::Start, Spot::End)
        };
        if unit == Unit::Character {
            anchor.editor.press_extending(far);
        } else {
            anchor.editor.drag(far);
        }
        focus.editor.press(near, unit);
        extend(&mut focus.editor);
        let mut parts = vec![anchor, focus];
        if is_backwards {
            parts.reverse();
        }
        let mut selection = Selection {
            pressed,
            area,
            parts,
            is_backwards,
            unit,
            column,
        };
        self.fill_selection(&mut selection, places);
        selection
    }

    /// Moves the end of a selection as a key does, on to the next text of the area if it's at
    /// the edge of one.
    fn move_selection(&self, mut last: Selection, motion: Motion) -> Selection {
        let is_vertical = matches!(motion, Motion::Up | Motion::Down);
        let Part { tag, editor } = last.focus();
        let tag = *tag;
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
        let find = |tag| places.iter().position(|place: &Place| place.tag == tag);
        let start = find(last.anchor().tag);
        let next = find(tag).and_then(|at| match motion {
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
        let Some((start, next)) = start.zip(next) else {
            if !is_empty {
                last.focus_mut().editor.move_by(motion, true);
            }
            return last;
        };
        last.unit = Unit::Character;
        let tag = places[next].tag;
        let from_window = self.to_window(tag).inverse();
        let origin = self.text(tag).map(|text| text.origin).unwrap_or_default();
        self.select_between(last, &places, (start, next), |editor| {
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
        let find = |part: Option<&Part>| {
            let tag = part?.tag;
            places.iter().position(|place| place.tag == tag)
        };
        let first = find(selection.parts.first());
        let last = find(selection.parts.last());
        let Some((first, last)) = first.zip(last).filter(|(first, last)| first < last) else {
            return false;
        };
        let between = places[first + 1..last].iter();
        let between =
            between.filter_map(|place| Some(Part::whole(place.tag, self.text(place.tag)?)));
        let end = selection.last();
        selection.parts.splice(1..end, between);
        true
    }

    /// The texts in a view that can be selected, as they're read.
    fn places(&self, tag: i32) -> Vec<Place> {
        self.places_in(tag, self.to_window(tag))
    }

    /// `to_window` is from the view's coordinates.
    fn places_in(&self, tag: i32, to_window: Affine) -> Vec<Place> {
        let (view, data) = self.mounted(tag);
        if view.text.as_ref().is_some_and(|text| text.selectable) {
            let area = to_window.transform_rect_bbox(size(data).to_rect());
            return vec![Place { tag, area }];
        }
        let to_window = to_window * Affine::translate(-view.scroll);
        let children = view.children.iter().filter_map(|child| {
            let (_, data) = self.mounted(*child);
            let placement = placement(data);
            if data.hidden || placement.determinant() == 0.0 {
                return None;
            }
            let places = self.places_in(*child, to_window * placement);
            let areas = places.iter().map(|place| place.area);
            Some((areas.reduce(|a, b| a.union(b))?, places))
        });
        in_rows(children.collect()).into_iter().flatten().collect()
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
            edits: false,
            copies: self.text_selected().is_some(),
            selects: true,
        };
        Some((self.selection.as_ref()?.anchor().tag, offer))
    }

    /// Selects while the mouse is held. `window` is its size.
    pub fn drag_selection(&mut self, position: Point, window: Size) {
        if let Some(selection) = self.selection.take() {
            let (position, _) = self.edges(selection.anchor().tag, position, window);
            self.selection = Some(self.extend_selection(selection, position, false));
        }
    }

    /// Scrolls while the mouse selects and is held past the edge of a view that can go on.
    /// Has to be called for each frame. Returns whether there's more to scroll.
    pub fn scroll_selection(&mut self, position: Point, window: Size, now: Instant) -> bool {
        let last = self.scrolling.selected.take();
        let Some(anchor) = self.selection.as_ref().map(|last| last.anchor().tag) else {
            return false;
        };
        let (_, past) = self.edges(anchor, position, window);
        if past.is_empty() {
            return false;
        }
        self.scrolling.selected = Some(now);
        let passed = last.map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        let passed = passed.min(LONGEST_FRAME).as_secs_f64();
        for (tag, distance) in past {
            let speed = |distance: f64| {
                let speed = (MIN_SPEED + distance.abs() * SPEED_PER_PIXEL).min(MAX_SPEED);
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

    /// The views around a text that can scroll towards a point outside of them, and how far
    /// that is from each in its own coordinates. Also gives the closest point that's shown, as
    /// what they hide isn't selected yet.
    fn edges(&self, mut tag: i32, mut position: Point, window: Size) -> (Point, Vec<(i32, Vec2)>) {
        let mut past = Vec::new();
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
        let Some(text) = self.text(tag).filter(|text| text.can_select()) else {
            return;
        };
        let mut part = Part::new(tag, text);
        if select(&mut part.editor) {
            let area = self.selection_area(tag);
            self.selection = Some(Selection::new(tag, area, part, Unit::Character));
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
        let places = selection.area.map(|area| self.places(area));
        let all: Vec<_> = places
            .unwrap_or_default()
            .iter()
            .filter_map(|place| Some(Part::whole(place.tag, self.text(place.tag)?)))
            .collect();
        selection.unit = Unit::Character;
        selection.column = None;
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
        let part = parts.find(|part| part.tag == tag)?;
        Some(&part.editor)
    }

    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    pub(super) fn text_selected(&self) -> Option<String> {
        let mut all = String::new();
        let mut last: Option<Rect> = None;
        for Part { tag, editor } in &self.selection.as_ref()?.parts {
            let (_, data) = self.mounted(*tag);
            let area = size(data).to_rect();
            let area = self.to_window(*tag).transform_rect_bbox(area);
            if let Some(last) = last {
                let is_beside = area.y0 < last.y1 - OVERLAP && last.y0 < area.y1 - OVERLAP;
                all.push(if is_beside { '\t' } else { '\n' });
            }
            last = Some(area);
            all.extend(editor.selected_text().split(VIEW));
        }
        (!all.is_empty()).then_some(all)
    }

    /// Has to be called after a transaction.
    pub(super) fn check_selection(&mut self) {
        let Some(mut selection) = self.selection.take() else {
            return;
        };
        let ends = selection.ends();
        if !ends.iter().all(|tag| self.is_shown(*tag)) {
            return;
        }
        selection.area = self.selection_area(ends[0]);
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
        let Some(mut selection) = self.selection.take() else {
            return;
        };
        // Those in between are looked up again after the transaction.
        let is_end = selection.ends().contains(&tag);
        let part = selection.parts.iter_mut().find(|part| part.tag == tag);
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

    /// Scrolls to the end that moves.
    fn show_selection(&mut self) {
        let Some(Part { tag, editor }) = self.selection.as_ref().map(Selection::focus) else {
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
    use runtime::{MountOperation, ROOT_TAG};

    use super::super::tests::{data, insert, set_text, view};
    use super::*;

    const AREA: i32 = 2;
    const WINDOW: Size = Size::new(200.0, 1000.0);

    /// An area with a text in each row. They're 20 tall, and in the tree from the last to the
    /// first.
    fn rows(texts: &[(i32, &str)]) -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut area = view(0.0, 0.0, 100.0, 200.0);
        area.selection_area = true;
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
        data(&mut tree, AREA).selection_area = false;
        assert_eq!(select(&mut tree, (0.0, 10.0), (99.0, 30.0)).unwrap(), "one");
        assert_eq!(select(&mut tree, (50.0, 150.0), (0.0, 10.0)), None);
    }
}
