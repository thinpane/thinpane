//! Modals, which cover the rest of the window wherever they are in the app's tree. Each is
//! a tree of its own, and a hidden view stands in for it where the app has it.

use std::{
    collections::HashSet,
    mem,
    time::{Duration, Instant},
};

use kurbo::{Affine, Size};
use thinpane_runtime::{ERRORS_ROOT_TAG, Frame, ModalAnimation, MountOperation, ViewData};

use super::{View, ViewTree};

/// How long it takes to open or close one.
const DURATION: Duration = Duration::from_millis(200);

pub(super) struct Modal {
    pub tag: i32,
    animation: ModalAnimation,
    /// How far it's open, from 0 to 1.
    openness: f64,
    /// When that changed last, while it's moving.
    moved: Option<Instant>,
    /// What gets the focus when it closes: what had it before, or what the app focused
    /// behind it since then.
    focus: Option<i32>,
    /// Everything in it, once the app has closed it. It's kept until it's out of sight.
    closing: Option<HashSet<i32>>,
}

impl Modal {
    /// Moves it for the time that went by. Returns whether it has to go on.
    fn step(&mut self, now: Instant, is_still: bool) -> bool {
        let end = if self.closing.is_some() { 0.0 } else { 1.0 };
        let passed = self.moved.map_or(Duration::ZERO, |moved| now - moved);
        let step = passed.div_duration_f64(DURATION);
        self.openness = if is_still || self.animation == ModalAnimation::None {
            end
        } else {
            self.openness + (end - self.openness).clamp(-step, step)
        };
        let is_moving = self.openness != end;
        self.moved = is_moving.then_some(now);
        is_moving
    }

    /// Where it's drawn in a window of this size, and how opaque.
    pub fn look(&self, window: Size) -> (Affine, f32) {
        // It slows down as it opens, and the other way around.
        let openness = 1.0 - (1.0 - self.openness).powi(3);
        match self.animation {
            ModalAnimation::Slide => {
                let down = window.height * (1.0 - openness);
                (Affine::translate((0.0, down)), 1.0)
            }
            _ => (Affine::IDENTITY, openness as f32),
        }
    }
}

/// The tag of what stands in for a modal. React Native's are all positive.
pub(super) fn stand_in(modal: i32) -> i32 {
    -modal
}

/// The view that stands in for a modal, which is neither drawn nor touched.
pub(super) fn stand_in_view(data: &ViewData) -> View {
    let nowhere = Frame {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
    View {
        data: Some(ViewData {
            frame: nowhere,
            hidden: true,
            ..data.clone()
        }),
        ..View::default()
    }
}

impl ViewTree {
    /// The open modal in front.
    pub fn front_modal(&self) -> Option<i32> {
        let mut open = self.modals.iter().filter(|modal| modal.closing.is_none());
        open.next_back().map(|modal| modal.tag)
    }

    /// What the mouse, the keyboard and assistive tools can get to: what's in here.
    pub(super) fn front(&self) -> i32 {
        self.front_modal().unwrap_or(self.root)
    }

    pub(super) fn is_modal(&self, tag: i32) -> bool {
        self.modals.iter().any(|modal| modal.tag == tag)
    }

    pub(super) fn set_modal(&mut self, tag: i32, animation: ModalAnimation) {
        if let Some(modal) = self.modals.iter_mut().find(|modal| modal.tag == tag) {
            modal.animation = animation;
        } else {
            self.modals.push(Modal {
                tag,
                animation,
                openness: 0.0,
                moved: None,
                focus: None,
                closing: None,
            });
        }
    }

    /// Whether a view is in a modal that the app has closed.
    pub(super) fn is_closing(&self, tag: i32) -> bool {
        let mut closing = self
            .modals
            .iter()
            .filter_map(|modal| modal.closing.as_ref());
        closing.any(|views| views.contains(&tag))
    }

    /// Has to be called before a transaction, to keep what's in the modals it deletes.
    /// Returns what had the focus before them, from front to back.
    pub(super) fn close_modals(&mut self, transaction: &[MountOperation]) -> Vec<i32> {
        if self.modals.is_empty() {
            return Vec::new();
        }
        let deleted = transaction.iter().filter_map(|operation| match operation {
            MountOperation::Delete { tag } => Some(*tag),
            _ => None,
        });
        let deleted: HashSet<_> = deleted.filter(|tag| self.is_modal(*tag)).collect();
        let mut focused = Vec::new();
        let mut above: Option<usize> = None;
        for index in (0..self.modals.len()).rev() {
            let Modal { tag, closing, .. } = &self.modals[index];
            if closing.is_some() {
                continue;
            }
            if !deleted.contains(tag) {
                above = Some(index);
                continue;
            }
            let mut views = HashSet::from([*tag]);
            self.collect(*tag, &mut views);
            let modal = &mut self.modals[index];
            modal.closing = Some(views);
            let focus = modal.focus.take();
            match above {
                // That one was opened from this one, which is gone when it closes.
                Some(above) => self.modals[above].focus = focus,
                None => focused.extend(focus),
            }
        }
        focused
    }

    fn collect(&self, tag: i32, views: &mut HashSet<i32>) {
        views.extend(self.all_nested(tag));
        for &child in &self.views[&tag].children {
            views.insert(child);
            self.collect(child, views);
        }
    }

    /// Has to be called once a transaction's views are there, with how many modals there
    /// were before, and what had the focus before those that it closed.
    pub(super) fn open_modals(&mut self, before: usize, focused: &[i32]) {
        if self.modals.len() <= before {
            return;
        }
        // Those inside of others are in front of them.
        let mut order = Vec::new();
        self.find_modals(self.root, &mut order);
        self.find_modals(ERRORS_ROOT_TAG, &mut order);
        self.modals[before..].sort_by_key(|modal| order.iter().position(|tag| *tag == modal.tag));
        self.modals[before].focus = focused.last().copied().or(self.focus.view);
    }

    /// Gives a view the focus once the modal in front of it closes. It's in this root or
    /// modal.
    pub(super) fn focus_later(&mut self, tag: i32, root: i32) {
        let is_open = |modal: &&mut Modal| modal.closing.is_none();
        let mut open = self.modals.iter_mut().filter(is_open);
        let is_behind = root == self.root || open.any(|modal| modal.tag == root);
        if is_behind && let Some(modal) = open.next() {
            modal.focus = Some(tag);
        }
    }

    /// Doesn't give a view the focus when a modal closes.
    pub(super) fn forget_focus(&mut self, tag: i32) {
        for modal in &mut self.modals {
            modal.focus.take_if(|focus| *focus == tag);
        }
    }

    fn find_modals(&self, tag: i32, found: &mut Vec<i32>) {
        for &child in &self.views[&tag].children {
            let modal = stand_in(child);
            if self.is_modal(modal) {
                found.push(modal);
                self.find_modals(modal, found);
            } else {
                self.find_modals(child, found);
            }
        }
    }

    /// Has to be called before drawing. Returns whether another frame is needed.
    pub fn move_modals(&mut self, now: Instant) -> bool {
        let mut is_moving = false;
        let mut closed = Vec::new();
        for mut modal in mem::take(&mut self.modals) {
            let moves = modal.step(now, self.reduces_motion);
            is_moving |= moves;
            match modal.closing {
                Some(views) if !moves => {
                    closed.push(stand_in(modal.tag));
                    closed.extend(views);
                }
                _ => self.modals.push(modal),
            }
        }
        for tag in closed {
            // What stands in for one can be in another that isn't closed yet.
            if !self.is_closing(tag) {
                self.delete(tag);
            }
        }
        is_moving
    }
}

#[cfg(test)]
mod tests {
    use kurbo::Point;

    use super::super::tests::{data, family, insert, view};
    use thinpane_runtime::ROOT_TAG;

    use super::*;

    fn open(tree: &mut ViewTree, tag: i32, parent: i32) {
        tree.apply(vec![
            MountOperation::Create { tag },
            MountOperation::SetModal {
                tag,
                animation: ModalAnimation::Fade,
            },
            MountOperation::Insert {
                tag,
                parent,
                index: 0,
                view: view(0.0, 0.0, 200.0, 100.0),
            },
        ]);
    }

    fn remove(tag: i32, parent: i32) -> [MountOperation; 2] {
        let index = 0;
        [
            MountOperation::Remove { tag, parent, index },
            MountOperation::Delete { tag },
        ]
    }

    fn hit(tree: &ViewTree) -> Option<i32> {
        let target = tree.hit_test(Point::new(15.0, 5.0));
        target.map(|target| target.tag)
    }

    #[test]
    fn keeps_what_closes_until_it_is_gone() {
        let mut tree = family();
        let before = tree.views.len();
        // Views 4 and 6 are in 2, which has the modal 8 now, and that has 10.
        open(&mut tree, 8, 2);
        insert(&mut tree, 12, 8, 0, view(0.0, 0.0, 50.0, 50.0));
        open(&mut tree, 10, 8);
        assert_eq!(hit(&tree), Some(10));
        let start = Instant::now();
        assert!(tree.move_modals(start));
        assert!(!tree.move_modals(start + DURATION));

        // The one inside closes first, and then the other too, halfway through.
        tree.apply(remove(10, 8).into());
        assert_eq!(hit(&tree), Some(12));
        assert!(tree.move_modals(start));
        tree.apply([remove(8, 2), remove(12, 8)].concat());
        assert_eq!(hit(&tree), Some(4));
        assert!(tree.move_modals(start + DURATION / 2));
        assert!(tree.move_modals(start + DURATION));
        assert_eq!(tree.modals.len(), 1);
        assert!(!tree.move_modals(start + DURATION * 2));
        assert_eq!(tree.views.len(), before);
    }

    #[test]
    fn focuses_what_is_behind_once_it_closes() {
        let focus = |tag| MountOperation::Focus { tag };
        // Two modals, the second opened from the first. Views 4 and 6 are behind both, and
        // 12 is in the first.
        let opened = || {
            let mut tree = family();
            open(&mut tree, 8, 2);
            insert(&mut tree, 12, 8, 0, view(0.0, 0.0, 50.0, 50.0));
            open(&mut tree, 10, 8);
            for tag in [4, 6, 12] {
                data(&mut tree, tag).focusable = true;
            }
            tree
        };
        let close_both = || [remove(10, 8), remove(12, 8), remove(8, 2)].concat();

        let mut tree = opened();
        tree.apply(vec![focus(4), focus(12), focus(6)]);
        assert_eq!(tree.focused(), None);
        tree.apply(remove(10, 8).into());
        assert_eq!(tree.focused(), Some(12));
        tree.apply([remove(12, 8), remove(8, 2)].concat());
        assert_eq!(tree.focused(), Some(6));

        let mut tree = opened();
        tree.apply(vec![focus(12), focus(6)]);
        tree.apply(close_both());
        assert_eq!(tree.focused(), Some(6));

        // Unless the app changes its mind.
        let mut tree = opened();
        tree.apply(vec![focus(6), MountOperation::Blur { tag: 6 }]);
        tree.apply(close_both());
        assert_eq!(tree.focused(), None);
    }

    #[test]
    fn closes_with_what_it_is_in() {
        let mut tree = family();
        tree.reduces_motion = true;
        open(&mut tree, 8, 4);
        assert!(!tree.move_modals(Instant::now()));
        let inner = [remove(8, 4), remove(4, 2)].concat();
        let outer = [remove(6, 2), remove(2, ROOT_TAG)].concat();
        tree.apply([inner, outer].concat());
        assert!(!tree.move_modals(Instant::now()));
        // The two roots.
        assert_eq!(tree.views.len(), 2);
    }
}
