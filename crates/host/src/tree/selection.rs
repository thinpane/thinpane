//! What's selected in a `Text` that allows it.

use kurbo::{Point, Rect};
use text::{Editor, Highlight, Unit};

use super::{Target, Text, ViewTree};
use crate::{colors, keys::Edit, menu::Offer};

/// What views in text are, which can't be copied as text.
const VIEW: char = '\u{fffc}';

pub struct Selection {
    /// The view with the text.
    tag: i32,
    /// Nothing is ever typed in it.
    pub(super) editor: Editor,
}

impl Selection {
    pub(super) fn new(tag: i32, text: &Text) -> Self {
        let mut editor = Editor::new(text.layout.text().to_owned(), false);
        editor.set_layout(text.layout.clone());
        Self { tag, editor }
    }

    /// Takes a new layout of the text. Returns false if what's selected isn't in it any
    /// more.
    fn follow(&mut self, text: &Text) -> bool {
        let new = text.layout.text();
        let end = self.editor.selection().end;
        let is_kept = text.can_select() && new.get(..end) == self.editor.text().get(..end);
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
    /// `extend`. Outside of text, nothing is selected any more.
    pub fn press_selection(
        &mut self,
        target: Option<Target>,
        position: Point,
        unit: Unit,
        extend: bool,
    ) {
        let last = self.selection.take();
        let Some(target) = target else {
            return;
        };
        let text = self
            .views
            .get(&target.tag)
            .and_then(|view| view.text.as_ref());
        let Some(text) = text.filter(|text| text.can_select()) else {
            return;
        };
        let last = last.filter(|last| extend && last.tag == target.tag);
        let extends = last.is_some();
        let mut selection = last.unwrap_or_else(|| Selection::new(target.tag, text));
        let point = target.from_window * position - text.origin;
        if extends {
            selection.editor.press_extending(point);
        } else {
            selection.editor.press(point, unit);
        }
        self.selection = Some(selection);
    }

    /// Whether it's text that was pressed last, and nothing else since.
    pub fn is_selecting(&self, pressed: i32) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|selection| selection.tag == pressed)
    }

    /// Whether a point in a view is on what's selected in it.
    pub(super) fn is_text_selected_at(&self, tag: i32, point: Point) -> bool {
        let text = self.views.get(&tag).and_then(|view| view.text.as_ref());
        let selection = self.selection.as_ref();
        let Some((text, selection)) = text.zip(selection.filter(|last| last.tag == tag)) else {
            return false;
        };
        let areas = selection.editor.selection_rects();
        areas.iter().any(|area| area.contains(point - text.origin))
    }

    pub(super) fn selection_menu(&self) -> Option<(i32, Offer)> {
        let offer = Offer {
            edits: false,
            copies: self.text_selected().is_some(),
            selects: true,
        };
        Some((self.selection.as_ref()?.tag, offer))
    }

    /// Selects while the mouse is held on a text.
    pub fn drag_selection(&mut self, position: Point) {
        let Some(tag) = self.selection.as_ref().map(|selection| selection.tag) else {
            return;
        };
        let from_window = self.to_window(tag).inverse();
        if let Some((selection, text)) = self.selected() {
            let point = from_window * position - text.origin;
            selection.editor.drag(point);
            self.show_selection();
        }
    }

    /// Changes what's selected like a key does in a `TextInput`. Returns false if the key
    /// does something else.
    pub fn select_with_key(&mut self, edit: &Edit) -> bool {
        let Some(selection) = &mut self.selection else {
            return false;
        };
        match edit {
            Edit::SelectAll => selection.editor.select_all(),
            Edit::Move {
                motion,
                extend: true,
            } => {
                selection.editor.move_by(*motion, true);
                self.show_selection();
            }
            _ => return false,
        }
        true
    }

    /// What's selected in a text.
    pub(super) fn selection_in(&self, tag: i32) -> Option<&Editor> {
        let selection = self.selection.as_ref()?;
        (selection.tag == tag).then_some(&selection.editor)
    }

    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }

    pub(super) fn text_selected(&self) -> Option<String> {
        let text = self.selection.as_ref()?.editor.selected_text();
        let text = text.replace(VIEW, "");
        (!text.is_empty()).then_some(text)
    }

    /// Has to be called after a transaction.
    pub(super) fn check_selection(&mut self) {
        let is_shown = |selection: &Selection| self.is_shown(selection.tag);
        if !self.selection.as_ref().is_some_and(is_shown) {
            self.selection = None;
        }
    }

    /// Has to be called when a text has another layout.
    pub(super) fn update_selection(&mut self, tag: i32) {
        if self.is_selecting(tag)
            && let Some((selection, text)) = self.selected()
            && !selection.follow(text)
        {
            self.selection = None;
        }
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

    fn selected(&mut self) -> Option<(&mut Selection, &Text)> {
        let selection = self.selection.as_mut()?;
        let text = self.views.get(&selection.tag)?.text.as_ref()?;
        Some((selection, text))
    }

    /// Scrolls to the end that moves.
    pub(super) fn show_selection(&mut self) {
        if let Some((selection, text)) = self.selected() {
            let end = selection.editor.cursor_rect() + text.origin;
            let tag = selection.tag;
            self.scroll_into_view(tag, end);
        }
    }
}
