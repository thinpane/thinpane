use std::{mem, sync::RwLock};

use reqwest::{
    Url,
    cookie::{CookieStore, Jar},
    header::HeaderValue,
};

/// The cookies servers have set. They're only kept in memory.
#[derive(Default)]
pub struct Cookies(RwLock<State>);

#[derive(Default)]
struct State {
    jar: Jar,
    is_used: bool,
}

impl Cookies {
    /// Returns whether any had been set.
    pub fn clear(&self) -> bool {
        mem::take(&mut *self.0.write().unwrap()).is_used
    }
}

impl CookieStore for Cookies {
    fn set_cookies(&self, headers: &mut dyn Iterator<Item = &HeaderValue>, url: &Url) {
        let mut state = self.0.write().unwrap();
        state.jar.set_cookies(headers, url);
        state.is_used = true;
    }

    fn cookies(&self, url: &Url) -> Option<HeaderValue> {
        self.0.read().unwrap().jar.cookies(url)
    }
}
