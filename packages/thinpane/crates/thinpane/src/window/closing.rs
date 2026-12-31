//! Decides what happens when the user closes the window.

use std::time::{Duration, Instant};

/// How long the app has to answer, before the user can close the window without it.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub struct Closing {
    /// Whether the app wants to be asked.
    pub asks: bool,
    /// Since when it hasn't answered.
    asked: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Close,
    AskApp,
    /// The app was asked just now.
    Wait,
}

impl Closing {
    pub fn new(asks: bool) -> Self {
        Self { asks, asked: None }
    }

    pub fn request(&mut self, now: Instant) -> Answer {
        if !self.asks {
            return Answer::Close;
        }
        match self.asked {
            None => {
                self.asked = Some(now);
                Answer::AskApp
            }
            // It's stuck.
            Some(asked) if now.duration_since(asked) >= PATIENCE => Answer::Close,
            Some(_) => Answer::Wait,
        }
    }

    pub fn answered(&mut self) {
        self.asked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_without_an_app_that_is_stuck() {
        let start = Instant::now();
        let mut closing = Closing::new(false);
        assert_eq!(closing.request(start), Answer::Close);

        closing.asks = true;
        assert_eq!(closing.request(start), Answer::AskApp);
        // A double click doesn't close it.
        assert_eq!(closing.request(start + PATIENCE / 4), Answer::Wait);
        closing.answered();
        assert_eq!(closing.request(start + PATIENCE), Answer::AskApp);
        assert_eq!(closing.request(start + PATIENCE * 2), Answer::Close);
    }
}
