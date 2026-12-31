//! What components can use to draw.

use std::collections::BTreeMap;

use kurbo::Size;
use peniko::ImageData;
use serde::Deserialize;
use thinpane_text::{Line, Style};

use crate::Nested;

/// What a component's view is drawn with.
pub struct Context<'a> {
    /// In logical pixels.
    pub size: Size,
    /// What's in the view, from back to front.
    pub nested: &'a [Nested],
    host: &'a dyn Host,
}

/// What only the one who draws a view has.
pub trait Host {
    fn line(&self, text: &str, style: &Style) -> Line;
    fn image(&self, tag: i32, source: &ImageSource, size: Size) -> Option<Image>;
}

impl<'a> Context<'a> {
    #[doc(hidden)]
    pub fn new(size: Size, nested: &'a [Nested], host: &'a dyn Host) -> Self {
        Self { size, nested, host }
    }

    /// Lays out text in a single line, with the app's fonts too. Only the style's font matters.
    pub fn line(&self, text: &str, style: &Style) -> Line {
        self.host.line(text, style)
    }

    /// The image of something that's nested. While drawing, it's loaded if it isn't there, and
    /// everything is drawn again when it is. The component then gets a `load` event, like
    /// React Native's `Image`.
    ///
    /// The size is how large it's shown, in logical pixels, to not have more pixels than it
    /// needs. It has all of them if that's zero.
    pub fn image(&self, nested: &Nested, source: &ImageSource, size: Size) -> Option<Image> {
        self.host.image(nested.tag, source, size)
    }
}

/// Where an image is, as in what `Image.resolveAssetSource` returns.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ImageSource {
    pub uri: String,
    /// For its server.
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Image {
    /// The file's size in pixels.
    pub size: Size,
    /// All of it, but maybe with fewer pixels.
    pub pixels: ImageData,
}
