//! Decides which images are loaded first.

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering::Relaxed},
};

/// Counts the frames that are drawn.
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
    frames: FrameCount,
    /// Zero if it never was.
    last_seen: AtomicU64,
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
    pub fn new(frames: &FrameCount) -> Self {
        Self {
            frames: frames.clone(),
            last_seen: AtomicU64::new(0),
        }
    }

    /// Has to be called in each frame that shows it.
    pub fn see(&self) {
        // The first frame can be drawn before any is counted.
        self.last_seen
            .store(self.frames.0.load(Relaxed).max(1), Relaxed);
    }

    pub fn need(&self) -> Need {
        match self.last_seen.load(Relaxed) {
            0 => Need::NotSeenYet,
            // The frame that's counted may not be drawn yet.
            seen if seen + 1 >= self.frames.0.load(Relaxed) => Need::Visible,
            _ => Need::Seen,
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
        let [passed, visible, first, second] = [(); 4].map(|()| Visibility::new(&frames));
        let needs = || [&passed, &first, &second, &visible].map(Visibility::need);
        // As they were asked for.
        assert_eq!(most_needed(needs().into_iter()), Some(0));
        frames.advance();
        passed.see();
        frames.advance();
        visible.see();
        frames.advance();
        visible.see();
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
