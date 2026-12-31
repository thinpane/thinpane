//! Leaves out frames that would show the same as the last one, like those of animations
//! that are out of view.

use std::{
    mem,
    time::{Duration, Instant},
};

use anyrender::recording::Scene;

/// How many frames aren't compared after one that was different. Comparing takes time, and
/// what moves in view goes on for a while.
const PAUSE: u32 = 30;

#[derive(Default)]
pub struct Frames {
    /// What was drawn last, if it's known.
    shown: Option<Scene>,
    /// How many aren't compared from now on.
    pause: u32,
    /// Whether the app asked for the next one, or else something that may need it even if
    /// it shows the same.
    is_for_app: bool,
    /// The screen only sets the pace for frames that it shows. After one that's left out,
    /// the app has to wait until this for the next.
    rests_until: Option<Instant>,
    /// Whether the app waits for that.
    is_awaited: bool,
}

impl Frames {
    /// The app wants a frame. Returns whether it can be drawn now.
    pub fn request(&mut self, now: Instant) -> bool {
        self.is_for_app = true;
        self.is_awaited = self.rests_until.is_some_and(|until| now < until);
        !self.is_awaited
    }

    /// When to draw a frame that the app waits for.
    pub fn next(&self) -> Option<Instant> {
        self.rests_until.filter(|_| self.is_awaited)
    }

    /// Has to be called before each frame. Returns whether to compare it with the last one, to
    /// leave it out if it shows the same. If it isn't, [`Frames::forget`] has to be called.
    pub fn start(&mut self) -> bool {
        self.rests_until = None;
        self.is_awaited = false;
        let is_for_app = mem::take(&mut self.is_for_app);
        let is_compared = is_for_app && self.pause == 0;
        self.pause = self.pause.saturating_sub(1);
        is_compared
    }

    /// Whether a frame shows the same as the last one. It's the last one from now on.
    pub fn is_shown(&mut self, scene: Scene) -> bool {
        let last = self.shown.replace(scene);
        let is_same = last == self.shown;
        if last.is_some() && !is_same {
            self.pause = PAUSE;
        }
        is_same
    }

    /// Has to be called when a frame was left out, with how long the screen shows one.
    pub fn leave_out(&mut self, now: Instant, interval: Duration) {
        self.rests_until = Some(now + interval);
    }

    /// Has to be called when the window may show something else than the last one that was
    /// compared.
    pub fn forget(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    use anyrender::PaintScene;
    use kurbo::{Affine, Rect};

    use super::*;

    #[test]
    fn keeps_the_pace() {
        let interval = Duration::from_millis(16);
        let start = Instant::now();
        let mut frames = Frames::default();
        assert!(frames.request(start));
        assert!(frames.start());
        frames.leave_out(start, interval);
        // Nobody waits for it yet.
        assert_eq!(frames.next(), None);
        assert!(!frames.request(start));
        assert_eq!(frames.next(), Some(start + interval));
        assert!(frames.request(start + interval));

        // One for something else comes at once.
        assert!(!frames.request(start));
        assert!(frames.start());
        assert_eq!(frames.next(), None);
        assert!(!frames.start());
    }

    #[test]
    fn knows_what_is_shown() {
        let scene = |width| {
            let mut scene = Scene::default();
            scene.push_clip_layer(
                peniko::Fill::NonZero,
                Affine::IDENTITY,
                &Rect::new(0.0, 0.0, width, 1.0),
            );
            scene
        };
        let mut frames = Frames::default();
        assert!(!frames.is_shown(scene(1.0)));
        assert!(frames.is_shown(scene(1.0)));
        assert!(!frames.is_shown(scene(2.0)));
        for _ in 0..PAUSE {
            frames.request(Instant::now());
            assert!(!frames.start());
            frames.forget();
        }
        frames.request(Instant::now());
        assert!(frames.start());
        assert!(!frames.is_shown(scene(2.0)));
        assert!(frames.is_shown(scene(2.0)));
        frames.forget();
        assert!(!frames.is_shown(scene(2.0)));
    }
}
