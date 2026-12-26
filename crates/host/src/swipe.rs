//! Fingers that scroll on a touchpad or a touchscreen, and how fast they were when they let go.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use kurbo::Vec2;

/// How long before the end counts, so that fingers that stopped first throw nothing.
const RECENT: Duration = Duration::from_millis(100);
/// In logical pixels a second. Slower ones are meant to stay where they are, and faster
/// ones only come from movements that arrive late and all at once.
const MIN_SPEED: f64 = 50.0;
const MAX_SPEED: f64 = 8000.0;

pub struct Swipe {
    /// The first view that it scrolled.
    pub tag: i32,
    moves: VecDeque<(Instant, Vec2)>,
}

impl Swipe {
    pub fn new(tag: i32) -> Self {
        Self {
            tag,
            moves: VecDeque::new(),
        }
    }

    pub fn move_by(&mut self, delta: Vec2, now: Instant) {
        self.forget_old(now);
        self.moves.push_back((now, delta));
    }

    /// How fast it is when it ends, in logical pixels a second.
    pub fn velocity(mut self, now: Instant) -> Vec2 {
        self.forget_old(now);
        // How long the first one took isn't known.
        let Some((start, _)) = self.moves.pop_front() else {
            return Vec2::ZERO;
        };
        let distance: Vec2 = self.moves.iter().map(|(_, delta)| *delta).sum();
        let passed = now.saturating_duration_since(start).as_secs_f64();
        let speed = distance.hypot() / passed;
        // It's not a number without any distance or time.
        if speed >= MIN_SPEED {
            distance.normalize() * speed.min(MAX_SPEED)
        } else {
            Vec2::ZERO
        }
    }

    fn forget_old(&mut self, now: Instant) {
        while let Some((time, _)) = self.moves.front()
            && now.saturating_duration_since(*time) > RECENT
        {
            self.moves.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The velocity after moves that are 10 ms apart, and a pause before the end.
    fn velocity(moves: &[f64], pause: u64) -> f64 {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut swipe = Swipe::new(1);
        let mut time = 0;
        for y in moves {
            time += 10;
            swipe.move_by(Vec2::new(0.0, *y), after(time));
        }
        swipe.velocity(after(time + pause)).y.round()
    }

    #[test]
    fn tells_how_fast_it_was() {
        assert_eq!(velocity(&[5.0, 10.0, 10.0], 0), 1000.0);
        assert_eq!(velocity(&[-5.0, -10.0, -10.0], 0), -1000.0);
        // Only the end counts.
        let mut moves = vec![50.0; 20];
        moves.extend([10.0; 11]);
        assert_eq!(velocity(&moves, 0), 1000.0);
        assert_eq!(velocity(&moves, 150), 0.0);
        // Too little to tell, too slow and too fast.
        assert_eq!(velocity(&[], 0), 0.0);
        assert_eq!(velocity(&[100.0], 0), 0.0);
        assert_eq!(velocity(&[0.4; 5], 0), 0.0);
        assert_eq!(velocity(&[500.0; 5], 0), MAX_SPEED);
    }
}
