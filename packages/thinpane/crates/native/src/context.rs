//! What components can use to draw.

use std::{collections::BTreeMap, fmt, sync::Arc};

use kurbo::Size;
use peniko::ImageData;
use serde::Deserialize;
use thinpane_text::{Glyphs, Line, Style};

use crate::Nested;

/// What a component's view is drawn with.
pub struct Context<'a> {
    /// In logical pixels.
    pub size: Size,
    /// How many physical pixels a logical one is.
    pub scale: f64,
    /// Whether the cursor of an [`Input`](crate::Input) is seen now, if it blinks.
    pub shows_cursor: bool,
    /// What's in the view, from back to front.
    pub nested: &'a [Nested],
    host: &'a dyn Host,
}

/// What only the one who draws a view has.
pub trait Host {
    fn line(&self, text: &str, style: &Style) -> Line;
    fn glyphs(&self, text: &str, style: &Style) -> Vec<Glyphs>;
    fn redraw(&self) -> Redraw;
    fn image(&self, tag: i32, source: &ImageSource, size: Size) -> Option<Image>;
}

impl<'a> Context<'a> {
    #[doc(hidden)]
    pub fn new(size: Size, scale: f64, nested: &'a [Nested], host: &'a dyn Host) -> Self {
        Self {
            size,
            scale,
            shows_cursor: true,
            nested,
            host,
        }
    }

    /// Lays out text in a single line, with the app's fonts too. Only the style's font matters.
    pub fn line(&self, text: &str, style: &Style) -> Line {
        self.host.line(text, style)
    }

    /// The same, to draw it with `draw_glyphs`. That's a lot faster than the outlines of letters,
    /// and as sharp as other text, but they have to be upright. There's one for each font.
    pub fn glyphs(&self, text: &str, style: &Style) -> Vec<Glyphs> {
        self.host.glyphs(text, style)
    }

    /// Draws the view again when something else than its properties changes.
    pub fn redraw(&self) -> Redraw {
        self.host.redraw()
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

/// Has a view drawn again, from any thread. Several requests before the next frame are one, and
/// while the view isn't shown, nothing happens until it is.
#[derive(Clone)]
pub struct Redraw(Arc<dyn Fn() + Send + Sync>);

impl Redraw {
    #[doc(hidden)]
    pub fn new(request: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(request))
    }

    pub fn request(&self) {
        (self.0)();
    }
}

impl fmt::Debug for Redraw {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Redraw")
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
