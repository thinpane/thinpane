//! When the text cursor is seen.

use std::time::{Duration, Instant};

/// How long it's seen, and then isn't.
const PERIOD: Duration = Duration::from_millis(500);

/// It stays after this long without a change, so that nothing is drawn while idle.
const LIMIT: Duration = Duration::from_secs(10);

/// The field, how often its text changed, and where it is in that.
type Cursor = (i32, i32, usize);

#[derive(Default)]
pub struct Blink {
    /// Where it is, and since when.
    cursor: Option<(Cursor, Instant)>,
}

impl Blink {
    /// Returns whether it's seen now. It is right after it moved.
    pub fn update(&mut self, cursor: Option<Cursor>, now: Instant) -> bool {
        let Some(cursor) = cursor else {
            self.cursor = None;
            return false;
        };
        match &self.cursor {
            Some((last, since)) if *last == cursor => {
                let elapsed = now.duration_since(*since);
                elapsed >= LIMIT || periods(elapsed).is_multiple_of(2)
            }
            _ => {
                self.cursor = Some((cursor, now));
                true
            }
        }
    }

    /// When it has to be drawn again.
    pub fn next(&self, now: Instant) -> Option<Instant> {
        let (_, since) = self.cursor.as_ref()?;
        let elapsed = now.duration_since(*since);
        (elapsed < LIMIT).then(|| *since + PERIOD * (periods(elapsed) + 1))
    }
}

fn periods(elapsed: Duration) -> u32 {
    (elapsed.as_millis() / PERIOD.as_millis()) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_after_a_while() {
        let start = Instant::now();
        let after = |milliseconds| start + Duration::from_millis(milliseconds);
        let cursor = Some((2, 0, 0));
        let mut blink = Blink::default();
        assert_eq!(blink.next(start), None);
        assert!(blink.update(cursor, start));
        assert_eq!(blink.next(start), Some(after(500)));
        assert!(!blink.update(cursor, after(500)));
        assert_eq!(blink.next(after(600)), Some(after(1000)));
        assert!(blink.update(cursor, after(1000)));

        // It's seen again as soon as it moves.
        assert!(!blink.update(cursor, after(1500)));
        let moved = Some((2, 1, 1));
        assert!(blink.update(moved, after(1600)));
        assert_eq!(blink.next(after(1600)), Some(after(2100)));

        // The last time it's drawn is for good.
        assert_eq!(blink.next(after(11_599)), Some(after(11_600)));
        assert!(blink.update(moved, after(11_600)));
        assert_eq!(blink.next(after(11_600)), None);
        assert!(!blink.update(None, after(11_700)));
    }
}
