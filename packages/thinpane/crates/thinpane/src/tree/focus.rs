//! Which view the keyboard goes to.

use super::{ViewTree, placement, size};
use kurbo::{Affine, Rect, Vec2};

#[derive(Default)]
pub struct Focus {
    pub view: Option<i32>,
    /// Whether it's marked, which only those who use the keyboard need.
    pub is_shown: bool,
    /// Whether the keyboard was used last.
    uses_keyboard: bool,
    /// The one the app was told about.
    reported: Option<i32>,
    /// Whether there are assistive tools that the app can point to something.
    is_assisted: bool,
    /// What it pointed them to, if that can't be focused.
    pub pointed: Option<i32>,
    /// The view that was pressed last, whether or not it can be focused.
    pub pressed: Option<i32>,
}

impl ViewTree {
    pub fn focused(&self) -> Option<i32> {
        self.focus.view
    }

    /// The view that lost the focus and the one that got it since the last call, if
    /// the app has to be told.
    pub fn take_focus_change(&mut self) -> Option<(Option<i32>, Option<i32>)> {
        let Focus { view, reported, .. } = &mut self.focus;
        (reported != view).then(|| (std::mem::replace(reported, *view), *view))
    }

    /// Has to be told before the app points to something.
    pub fn set_assisted(&mut self, is_assisted: bool) {
        self.focus.is_assisted = is_assisted;
    }

    /// Focuses a view that can be, and scrolls to it. One behind a modal gets the focus
    /// once that closes.
    pub(super) fn focus(&mut self, tag: i32) {
        if self.can_focus(tag) {
            self.set_focus(Some(tag));
            // Pressing it with the mouse leaves it as it is instead.
            if let Some(field) = self.field_mut(tag) {
                field.show_cursor();
            }
            self.show_view(tag);
        } else if self.is_focusable(tag)
            && let Some(root) = self.shown_root(tag)
        {
            self.focus_later(tag, root);
        }
    }

    pub(super) fn blur(&mut self, tag: i32) {
        self.forget_focus(tag);
        if self.focus.view == Some(tag) {
            self.set_focus(None);
        }
    }

    /// Focuses the view that was pressed with the mouse or one around it, or none if
    /// they can't be.
    pub fn focus_pressed(&mut self, pressed: Option<i32>) {
        self.focus.uses_keyboard = false;
        self.focus.pressed = pressed;
        let mut next = pressed;
        while let Some(tag) = next
            && !self.can_focus(tag)
        {
            next = self.views.get(&tag).and_then(|view| view.parent);
        }
        self.set_focus(next);
    }

    /// Focuses the next view, or the one before. After the last comes the first.
    pub fn move_focus(&mut self, is_backwards: bool) {
        self.focus.uses_keyboard = true;
        let mut views = Vec::new();
        self.find_focusable(self.front(), &mut views);
        let Some(last) = views.len().checked_sub(1) else {
            return;
        };
        let start = self.focus.view.or(self.focus.pointed);
        let current = views.iter().position(|tag| Some(*tag) == start);
        let next = match (current, is_backwards) {
            (Some(index), false) if index < last => index + 1,
            (_, false) => 0,
            (Some(index), true) if index > 0 => index - 1,
            (_, true) => last,
        };
        let next = views[next];
        self.focus(next);
        if let Some(field) = &mut self.view_mut(next).input {
            field.select_line();
        }
    }

    /// Takes the focus from a view that can't have it any more.
    pub(super) fn check_focus(&mut self) {
        if let Some(tag) = self.focus.view
            && !self.can_focus(tag)
        {
            self.set_focus(None);
        }
        if let Some(tag) = self.focus.pointed
            && !self.is_shown(tag)
        {
            self.focus.pointed = None;
        }
    }

    /// Gives the focus back after modals closed, to the first of these that can have it.
    pub(super) fn restore_focus(&mut self, before: &[i32]) {
        let mut before = before.iter().copied();
        if self.focus.view.is_none()
            && let Some(tag) = before.find(|tag| self.can_focus(*tag))
        {
            self.set_focus(Some(tag));
        }
    }

    /// Focuses a view for assistive tools. Only they notice if it can't be focused, and
    /// then the keyboard goes on from there.
    pub(super) fn point_to(&mut self, tag: i32) {
        if !self.focus.is_assisted {
            return;
        }
        if self.can_focus(tag) {
            self.focus(tag);
        } else if let Some(told) = self.told_around(tag)
            && self.is_shown(told)
        {
            self.set_focus(None);
            self.focus.pointed = Some(told);
            self.focus.pressed = Some(told);
            self.show_view(told);
        }
    }

    fn show_view(&mut self, tag: i32) {
        let (_, data) = self.mounted(tag);
        self.scroll_into_view(tag, size(data).to_rect());
    }

    fn set_focus(&mut self, view: Option<i32>) {
        self.focus.pointed = None;
        if self.focus.view != view {
            if view.is_some_and(|view| self.fields.contains(&view) || self.input(view).is_some()) {
                self.selection = None;
            }
            let lost = std::mem::replace(&mut self.focus.view, view);
            for (tag, is_focused) in [(lost, false), (view, true)] {
                if let Some(input) = tag.and_then(|tag| self.input(tag)) {
                    input.set_focused(is_focused && self.is_active);
                }
                let view = tag.and_then(|tag| self.views.get_mut(&tag));
                if let Some(field) = view.and_then(|view| view.input.as_mut()) {
                    field.set_focused(is_focused);
                }
            }
            self.focus.is_shown = self.focus.uses_keyboard;
        } else if self.focus.uses_keyboard {
            self.focus.is_shown = true;
        }
    }

    /// Adds those in a view, in the order they're read. What the app pointed to is among them,
    /// to go on from there.
    fn find_focusable(&self, tag: i32, found: &mut Vec<i32>) {
        for child in self.read_children(&self.views[&tag]) {
            let (_, data) = self.mounted(child);
            if data.focusable || self.focus.pointed == Some(child) {
                found.push(child);
            }
            self.find_focusable(child, found);
        }
    }

    fn can_focus(&self, tag: i32) -> bool {
        self.is_focusable(tag) && self.is_shown(tag)
    }

    fn is_focusable(&self, tag: i32) -> bool {
        let data = self.views.get(&tag).and_then(|view| view.data.as_ref());
        data.is_some_and(|data| data.focusable)
    }

    /// Whether neither it nor a view around it is hidden, and it isn't behind a modal.
    pub(super) fn is_shown(&self, tag: i32) -> bool {
        self.shown_root(tag) == Some(self.front())
    }

    /// The root or the modal that a view is in, unless it or a view around it is hidden.
    fn shown_root(&self, mut tag: i32) -> Option<i32> {
        loop {
            let view = self.views.get(&tag)?;
            if view.data.as_ref().is_some_and(|data| data.hidden) {
                return None;
            }
            match view.parent {
                Some(parent) => tag = parent,
                None => return Some(tag),
            }
        }
    }

    /// Scrolls the views around one as little as needed to show an area in it.
    pub(super) fn scroll_into_view(&mut self, mut tag: i32, mut area: Rect) {
        while let Some(parent) = self.views[&tag].parent {
            let (_, data) = self.mounted(tag);
            area = placement(data).transform_rect_bbox(area);
            let around = &self.views[&parent];
            let Some(data) = &around.data else {
                return;
            };
            if data.scrolling.enabled {
                let shown = size(data);
                let scroll = around.scroll;
                let to = Vec2::new(
                    nearest(scroll.x, shown.width, area.x0, area.x1),
                    nearest(scroll.y, shown.height, area.y0, area.y1),
                );
                // Otherwise it can go on moving.
                if to != scroll {
                    self.scroll_to(parent, to);
                }
            }
            area = Affine::translate(-self.views[&parent].scroll).transform_rect_bbox(area);
            tag = parent;
        }
    }
}

/// How far to scroll to show what's from `start` to `end`. Where it starts matters
/// most, if there isn't enough space.
fn nearest(scroll: f64, space: f64, start: f64, end: f64) -> f64 {
    scroll.max(end - space).min(start)
}

#[cfg(test)]
mod tests {
    use thinpane_runtime::MountOperation;

    use super::super::tests::{data, family, view};
    use super::*;

    #[test]
    fn scrolls_as_little_as_needed() {
        assert_eq!(nearest(50.0, 100.0, 60.0, 80.0), 50.0);
        assert_eq!(nearest(50.0, 100.0, 20.0, 40.0), 20.0);
        assert_eq!(nearest(50.0, 100.0, 140.0, 160.0), 60.0);
        assert_eq!(nearest(50.0, 100.0, 80.0, 300.0), 80.0);
    }

    #[test]
    fn loses_focus_with_the_view() {
        let mut tree = family();
        data(&mut tree, 6).focusable = true;
        let focus = |tree: &mut ViewTree| {
            tree.apply(vec![MountOperation::Focus { tag: 6 }]);
            assert_eq!(tree.take_focus_change(), Some((None, Some(6))));
        };
        let lost = Some((Some(6), None));

        // This one can't be focused.
        tree.apply(vec![MountOperation::Focus { tag: 4 }]);
        assert_eq!(tree.take_focus_change(), None);

        focus(&mut tree);
        tree.apply(vec![MountOperation::Blur { tag: 4 }]);
        assert_eq!(tree.take_focus_change(), None);
        tree.apply(vec![MountOperation::Blur { tag: 6 }]);
        assert_eq!(tree.take_focus_change(), lost);

        // With the view around it.
        focus(&mut tree);
        let mut hidden = view(10.0, 0.0, 50.0, 50.0);
        hidden.hidden = true;
        tree.apply(vec![MountOperation::Update {
            tag: 2,
            view: hidden,
        }]);
        assert_eq!(tree.take_focus_change(), lost);

        data(&mut tree, 2).hidden = false;
        focus(&mut tree);
        let index = tree.views[&2].children.iter().position(|tag| *tag == 6);
        tree.apply(vec![
            MountOperation::Remove {
                tag: 6,
                parent: 2,
                index: index.unwrap(),
            },
            MountOperation::Delete { tag: 6 },
        ]);
        assert_eq!(tree.take_focus_change(), lost);
    }
}
