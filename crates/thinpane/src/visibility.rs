//! Decides which images are loaded first.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
};

/// Counts the frames that a window draws.
#[derive(Debug, Clone, Default)]
pub struct FrameCount(Arc<AtomicU64>);

impl FrameCount {
    pub fn advance(&self) {
        self.0.fetch_add(1, Relaxed);
    }
}

/// When something was last on screen.
#[derive(Debug, Default)]
pub struct Visibility {
    /// The window that showed it, and its frame then.
    last_seen: Mutex<Option<(FrameCount, u64)>>,
}

/// What comes first is the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    Visible,
    /// It's probably about to be.
    NotSeenYet,
    /// It was scrolled away.
    Seen,
}

impl Visibility {
    /// Has to be called in each frame that shows it, with those of the window.
    pub fn see(&self, frames: &FrameCount) {
        let frame = frames.0.load(Relaxed);
        *self.last_seen.lock().unwrap() = Some((frames.clone(), frame));
    }

    pub fn need(&self) -> Need {
        match &*self.last_seen.lock().unwrap() {
            None => Need::NotSeenYet,
            // The frame that's counted may not be drawn yet.
            Some((frames, seen)) if seen + 1 >= frames.0.load(Relaxed) => Need::Visible,
            Some(_) => Need::Seen,
        }
    }
}

/// The place of what's needed most, or else of the first.
pub fn most_needed(needs: impl Iterator<Item = Need>) -> Option<usize> {
    let (place, _) = needs.enumerate().min_by_key(|(_, need)| *need)?;
    Some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_what_is_visible_first() {
        let frames = FrameCount::default();
        let [passed, visible, first, second] = [(); 4].map(|()| Visibility::default());
        let needs = || [&passed, &first, &second, &visible].map(Visibility::need);
        // As they were asked for.
        assert_eq!(most_needed(needs().into_iter()), Some(0));
        frames.advance();
        passed.see(&frames);
        frames.advance();
        visible.see(&frames);
        frames.advance();
        visible.see(&frames);
        assert_eq!(
            needs(),
            [
                Need::Seen,
                Need::NotSeenYet,
                Need::NotSeenYet,
                Need::Visible
            ]
        );
        assert_eq!(most_needed(needs().into_iter()), Some(3));
        assert_eq!(most_needed(needs()[..3].iter().copied()), Some(1));
        // Before the next frame is drawn.
        frames.advance();
        assert_eq!(visible.need(), Need::Visible);
        assert_eq!(most_needed([].into_iter()), None);
    }
}
