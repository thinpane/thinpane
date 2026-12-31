//! What JavaScript waits for.

use cxx::UniquePtr;

use crate::ffi::{self, CachedImage};

/// JavaScript waits for the size of an image.
pub struct ImageSizePromise(pub(crate) UniquePtr<ffi::ImageSizePromise>);

// SAFETY: it passes the size on to JavaScript's thread.
unsafe impl Send for ImageSizePromise {}

impl ImageSizePromise {
    /// Tells JavaScript the width and height in pixels, or why there are none. It
    /// can be called on any thread.
    pub fn settle(mut self, size: Result<(u32, u32), String>) {
        match size {
            Ok((width, height)) => self.0.pin_mut().resolve(width, height),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits to know whether something is so, or was done.
pub struct BooleanPromise(pub(crate) UniquePtr<ffi::BooleanPromise>);

// SAFETY: it passes the result on to JavaScript's thread.
unsafe impl Send for BooleanPromise {}

impl BooleanPromise {
    /// Tells JavaScript the answer, or why there's none. It can be called on any
    /// thread.
    pub fn settle(mut self, answer: Result<bool, String>) {
        match answer {
            Ok(answer) => self.0.pin_mut().resolve(answer),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits for a text.
pub struct TextPromise(pub(crate) UniquePtr<ffi::TextPromise>);

// SAFETY: it passes the text on to JavaScript's thread.
unsafe impl Send for TextPromise {}

impl TextPromise {
    /// It can be called on any thread.
    pub fn resolve(mut self, text: &str) {
        self.0.pin_mut().resolve(text);
    }

    /// Tells JavaScript the text, or why there's none. It can be called on any thread.
    pub(crate) fn settle(mut self, text: Result<String, String>) {
        match text {
            Ok(text) => self.resolve(&text),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits for an `ArrayBuffer`.
pub(crate) struct BytesPromise(pub(crate) UniquePtr<ffi::BytesPromise>);

// SAFETY: it passes the bytes on to JavaScript's thread.
unsafe impl Send for BytesPromise {}

impl BytesPromise {
    /// Tells JavaScript the bytes, or why there are none. It can be called on any thread.
    pub fn settle(mut self, bytes: Result<Vec<u8>, String>) {
        match bytes {
            Ok(bytes) => self.0.pin_mut().resolve(bytes),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits to know where images are.
pub struct ImageQueryPromise(pub(crate) UniquePtr<ffi::ImageQueryPromise>);

// SAFETY: it passes the images on to JavaScript's thread.
unsafe impl Send for ImageQueryPromise {}

impl ImageQueryPromise {
    /// It can be called on any thread.
    pub fn resolve(mut self, images: Vec<CachedImage>) {
        self.0.pin_mut().resolve(images);
    }
}
