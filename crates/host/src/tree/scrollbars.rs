//! Which views have scrollbars, and how the mouse uses them.

use std::time::Instant;

use anyrender::PaintScene;
use kurbo::{Affine, Point, Vec2};
use runtime::ViewData;

use super::{Target, View, ViewTree};
use crate::{
    boxes,
    scrollbars::{Axis, Content},
};

impl ViewTree {
    fn bars_of(view: &View, data: &ViewData) -> Option<Content> {
        let inside = boxes::inside(data);
        let radii = inside.radii;
        let corners = [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ];
        let mut content = Content {
            area: inside.rect,
            radius: corners
                .iter()
                .fold(0.0, |most, corner| corner.x.max(corner.y).max(most)),
            scroll: view.scroll,
            range: Vec2::ZERO,
            is_white: data.scrolling.has_white_bars,
        };
        if let Some(field) = &view.input {
            if field.is_multiline() {
                content.scroll = field.scroll();
                content.range = field.scroll_range();
            }
        } else {
            let scrolling = &data.scrolling;
            if scrolling.has_horizontal_bar {
                content.range.x = scrolling.range.x.into();
            }
            if scrolling.has_vertical_bar {
                content.range.y = scrolling.range.y.into();
            }
        }
        (content.range != Vec2::ZERO).then_some(content)
    }

    /// Whether the user can scroll it.
    fn is_usable(view: &View, data: &ViewData) -> bool {
        view.input.is_some() || data.scrolling.enabled
    }

    pub(super) fn draw_scrollbars(&self, tag: i32, scene: &mut impl PaintScene, transform: Affine) {
        let (view, data) = self.mounted(tag);
        if let Some(content) = Self::bars_of(view, data) {
            let is_kept = data.scrolling.keeps_bars;
            self.bars.draw(tag, &content, is_kept, scene, transform);
        }
    }

    /// Whether the mouse can use a scrollbar at a point in a view.
    pub(super) fn is_on_scrollbar(&self, tag: i32, point: Point) -> bool {
        self.scrollbar_at(tag, point).is_some()
    }

    fn scrollbar_at(&self, tag: i32, point: Point) -> Option<Axis> {
        let (view, data) = self.mounted(tag);
        let content = Self::bars_of(view, data).filter(|_| Self::is_usable(view, data))?;
        let is_kept = data.scrolling.keeps_bars;
        self.bars.at(tag, &content, is_kept, point)
    }

    /// Has to be called when the mouse moved, with what's under it. Shows the scrollbars of
    /// the views around that. Returns whether that needs a frame.
    pub fn touch_scrollbars(&mut self, target: Option<Target>, now: Instant) -> bool {
        let mut shown = Vec::new();
        let mut next = target.map(|target| target.tag);
        while let Some(tag) = next
            && let Some(view) = self.views.get(&tag)
        {
            if let Some(data) = &view.data
                && Self::is_usable(view, data)
                && Self::bars_of(view, data).is_some()
            {
                shown.push(tag);
            }
            next = view.parent;
        }
        self.bars.touch(shown.into_iter(), now)
    }

    /// Widens the scrollbar under the mouse, if there's one. Returns whether that needs a
    /// frame.
    pub fn hover_scrollbar(&mut self, target: Option<Target>, mouse: Option<Point>) -> bool {
        let bar = target.zip(mouse).and_then(|(target, mouse)| {
            let axis = self.scrollbar_at(target.tag, target.from_window * mouse)?;
            Some((target.tag, axis))
        });
        self.bars.hover(bar)
    }

    /// Uses the scrollbar at a point in the window, if there's one. Then the mouse is only
    /// for it until [`ViewTree::release_scrollbar`].
    pub fn press_scrollbar(&mut self, mouse: Point) -> bool {
        let Some(Target {
            tag, from_window, ..
        }) = self.hit_test(mouse)
        else {
            return false;
        };
        let point = from_window * mouse;
        let (view, data) = self.mounted(tag);
        let Some((axis, content)) = self.scrollbar_at(tag, point).zip(Self::bars_of(view, data))
        else {
            return false;
        };
        let delta = self.bars.press((tag, axis), &content, point, mouse);
        self.scroll_content(tag, content.scroll + delta);
        true
    }

    /// Scrolls with the bar that the mouse holds. Returns whether there's one.
    pub fn drag_scrollbar(&mut self, mouse: Point) -> bool {
        let Some(tag) = self.bars.dragged() else {
            return false;
        };
        let (view, data) = self.mounted(tag);
        let to_window = self.to_window(tag);
        if let Some(content) = Self::bars_of(view, data)
            && to_window.determinant() != 0.0
        {
            let point = to_window.inverse() * mouse;
            if let Some(to) = self.bars.drag(&content, point, mouse) {
                self.scroll_content(tag, to);
            }
        }
        true
    }

    pub fn is_dragging_scrollbar(&self) -> bool {
        self.bars.dragged().is_some()
    }

    /// Returns where the mouse is, if it held one.
    pub fn release_scrollbar(&mut self) -> Option<Point> {
        self.bars.release()
    }

    /// Scrolls a view or the text in it.
    fn scroll_content(&mut self, tag: i32, to: Vec2) {
        if let Some(field) = self.field_mut(tag) {
            field.scroll_by(to - field.scroll());
        } else {
            self.scroll_to(tag, to);
        }
    }
}
