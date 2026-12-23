use std::sync::Arc;

use anyrender::{AntiAliasing, Paint, PaintScene};
use kurbo::{Affine, Rect};
use peniko::{Extend, Fill, ImageBrushRef, ImageSampler};
use runtime::{Frame, Image, ResizeMode};

use crate::image_loader::{ImageLoader, Loading, Request};

/// What the app is told about an image.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageEvent {
    Started,
    /// With the file's size in pixels.
    Loaded((u32, u32)),
    Failed(String),
}

/// The last thing the app was told about the current image.
#[derive(Default, PartialEq)]
enum Told {
    #[default]
    Nothing,
    Started,
    Done,
}

/// What an `Image` shows.
#[derive(Default)]
pub struct ImageView {
    uri: Arc<str>,
    /// Nothing before it's first set.
    image: Option<Image>,
    /// Stays until the next one is done, so that nothing flickers.
    shown: Option<Arc<Loading>>,
    next: Option<Arc<Loading>>,
    told: Told,
}

impl ImageView {
    pub fn set(&mut self, image: Image) {
        if *self.uri != *image.uri {
            self.uri = image.uri.as_str().into();
            self.next = None;
            self.told = Told::Nothing;
            if self.uri.is_empty() {
                self.shown = None;
            }
        }
        self.image = Some(image);
    }

    /// Loads what's needed to show it on a screen with this scale. Returns whether
    /// that's done. The app is told once for each image, not for each size.
    pub fn load(
        &mut self,
        loader: &mut ImageLoader,
        scale: f64,
        mut tell: impl FnMut(ImageEvent),
    ) -> bool {
        if self.told == Told::Nothing && !self.uri.is_empty() {
            self.told = Told::Started;
            tell(ImageEvent::Started);
        }
        let is_done = self.load_needed(loader, scale);
        if self.told == Told::Started
            && let Some(result) = self.current().and_then(Loading::result)
        {
            let event = match result {
                Ok(picture) => ImageEvent::Loaded(picture.size),
                Err(reason) => ImageEvent::Failed(reason.to_owned()),
            };
            self.told = Told::Done;
            tell(event);
        }
        is_done
    }

    /// What's shown, unless it's still the image before.
    fn current(&self) -> Option<&Loading> {
        let shown = self.shown.as_deref();
        shown.filter(|shown| shown.request.uri == self.uri)
    }

    fn load_needed(&mut self, loader: &mut ImageLoader, scale: f64) -> bool {
        loop {
            // One at a time, also while the view keeps growing.
            if let Some(next) = &self.next {
                if next.result().is_none() {
                    return false;
                }
                self.shown = self.next.take();
            }
            let Some(placing) = self.placing(scale) else {
                return true;
            };
            if !self.needs_load(&placing) {
                return true;
            }
            self.next = Some(loader.load(Request {
                uri: self.uri.clone(),
                placing,
            }));
        }
    }

    fn needs_load(&self, placing: &Placing) -> bool {
        if self.uri.is_empty() {
            return false;
        }
        let Some(shown) = self.current() else {
            return true;
        };
        // One that failed isn't tried again.
        let Some(Ok(picture)) = shown.result() else {
            return false;
        };
        let place = placing.place(picture.size);
        let is_too_small = |shown: u32, decoded: u32, whole: u32| decoded < shown.min(whole);
        is_too_small(place.width, picture.pixels.width, picture.size.0)
            || is_too_small(place.height, picture.pixels.height, picture.size.1)
    }

    fn placing(&self, scale: f64) -> Option<Placing> {
        let image = self.image.as_ref()?;
        let to_pixels = |length: f32| (f64::from(length) * scale).round() as u32;
        let area = (to_pixels(image.area.width), to_pixels(image.area.height));
        let scale = scale / f64::from(image.scale);
        Some(Placing::new(image.resize_mode, area, scale))
    }

    /// Where it can be drawn, in the view's coordinates.
    pub fn bounds(&self) -> Rect {
        self.image.as_ref().map_or(Rect::ZERO, |image| {
            let Frame {
                x,
                y,
                width,
                height,
            } = image.area;
            Rect::from_origin_size((x, y), (f64::from(width), f64::from(height)))
        })
    }

    pub fn draw(&self, scene: &mut impl PaintScene, transform: Affine, scale: f64) {
        let Some(Ok(picture)) = self.shown.as_ref().and_then(|shown| shown.result()) else {
            return;
        };
        let Some(placing) = self.placing(scale) else {
            return;
        };
        let place = placing.place(picture.size);
        let (width, height) = placing.area;
        let area = Rect::new(0.0, 0.0, width.into(), height.into());
        let pixels = &picture.pixels;
        let position = (f64::from(place.x), f64::from(place.y));
        let size = (f64::from(place.width), f64::from(place.height));
        let (shape, extend) = if placing.mode == ResizeMode::Repeat {
            (area, Extend::Repeat)
        } else {
            let whole = Rect::from_origin_size(position, size);
            (whole.intersect(area), Extend::Pad)
        };
        if shape.is_zero_area() {
            return;
        }
        // Placed in physical pixels, so that it's as sharp as it can be.
        let origin = self.bounds().origin().to_vec2();
        let transform = transform * Affine::translate(origin) * Affine::scale(1.0 / scale);
        let to_place = Affine::translate(position)
            * Affine::scale_non_uniform(
                size.0 / f64::from(pixels.width),
                size.1 / f64::from(pixels.height),
            );
        let sampler = ImageSampler::default().with_extend(extend);
        scene.fill(
            Fill::NonZero,
            transform,
            Paint::Image(ImageBrushRef {
                image: pixels,
                sampler,
            }),
            Some(to_place),
            &shape,
            AntiAliasing::Enabled,
        );
    }
}

/// How an image is placed in an area, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placing {
    mode: ResizeMode,
    area: (u32, u32),
    /// How many physical pixels one of its own is at its own size, as the bits of
    /// an `f64`.
    scale: u64,
}

/// Where an image is in its area. With `ResizeMode::Repeat`, the first of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Placing {
    pub fn new(mode: ResizeMode, area: (u32, u32), scale: f64) -> Self {
        Self {
            mode,
            area,
            scale: scale.to_bits(),
        }
    }

    /// Places an image that has this size in pixels.
    pub fn place(&self, size: (u32, u32)) -> Place {
        let fill = |area: u32, length: u32| f64::from(area) / f64::from(length.max(1));
        let (fill_x, fill_y) = (fill(self.area.0, size.0), fill(self.area.1, size.1));
        let own = f64::from_bits(self.scale);
        let fit = fill_x.min(fill_y);
        let (scale_x, scale_y) = match self.mode {
            ResizeMode::Stretch => (fill_x, fill_y),
            ResizeMode::Contain => (fit, fit),
            ResizeMode::Center | ResizeMode::Repeat => (own.min(fit), own.min(fit)),
            ResizeMode::None => (own, own),
            _ => (fill_x.max(fill_y), fill_x.max(fill_y)),
        };
        let resize = |length: u32, scale: f64| (f64::from(length) * scale).round().max(1.0) as u32;
        let (width, height) = (resize(size.0, scale_x), resize(size.1, scale_y));
        let center = |area: u32, length: u32| match self.mode {
            ResizeMode::Repeat | ResizeMode::None => 0,
            _ => ((f64::from(area) - f64::from(length)) / 2.0).floor() as i32,
        };
        Place {
            x: center(self.area.0, width),
            y: center(self.area.1, height),
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use super::*;

    #[test]
    fn places_images() {
        let small = (40, 20);
        let large = (400, 100);
        for (mode, size, expected) in [
            (ResizeMode::Cover, small, (-50, 0, 200, 100)),
            (ResizeMode::Cover, large, (-150, 0, 400, 100)),
            (ResizeMode::Contain, small, (0, 25, 100, 50)),
            (ResizeMode::Contain, large, (0, 37, 100, 25)),
            (ResizeMode::Stretch, small, (0, 0, 100, 100)),
            // At twice its size in pixels.
            (ResizeMode::Center, small, (10, 30, 80, 40)),
            (ResizeMode::Center, large, (0, 37, 100, 25)),
            (ResizeMode::Repeat, small, (0, 0, 80, 40)),
            (ResizeMode::Repeat, large, (0, 0, 100, 25)),
            (ResizeMode::None, small, (0, 0, 80, 40)),
            (ResizeMode::None, large, (0, 0, 800, 200)),
        ] {
            let Place {
                x,
                y,
                width,
                height,
            } = Placing::new(mode, (100, 100), 2.0).place(size);
            assert_eq!((x, y, width, height), expected, "{mode:?} {size:?}");
        }
    }

    fn image(name: &str, width: f32) -> Image {
        let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../images/tests/files");
        Image {
            uri: format!("{files}/{name}"),
            scale: 1.0,
            resize_mode: ResizeMode::Cover,
            area: Frame {
                x: 0.0,
                y: 0.0,
                width,
                height: width / 2.0,
            },
        }
    }

    /// Loads until it's done, and returns what the app is told.
    fn load(
        view: &mut ImageView,
        loader: &mut ImageLoader,
        loaded: &Receiver<()>,
        scale: f64,
    ) -> Vec<ImageEvent> {
        let mut events = Vec::new();
        while !view.load(loader, scale, |event| events.push(event)) {
            loaded.recv().unwrap();
        }
        events
    }

    /// Whether it's done already, without telling the app anything.
    fn is_loaded(view: &mut ImageView, loader: &mut ImageLoader, scale: f64) -> bool {
        view.load(loader, scale, |event| panic!("the app was told {event:?}"))
    }

    /// How wide the decoded picture is.
    fn width(view: &ImageView) -> Option<u32> {
        let picture = view.shown.as_ref()?.result()?.ok()?;
        Some(picture.pixels.width)
    }

    #[test]
    fn loads_larger_images_when_needed() {
        const LOADED: [ImageEvent; 2] = [ImageEvent::Started, ImageEvent::Loaded((40, 20))];
        let (sender, loaded) = channel();
        let mut loader = ImageLoader::new(Arc::default(), move || {
            let _ = sender.send(());
        });
        let mut view = ImageView::default();
        assert!(is_loaded(&mut view, &mut loader, 1.0));

        view.set(image("quarters.png", 10.0));
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), LOADED);
        assert_eq!(width(&view), Some(10));
        // It grows, and the old one stays meanwhile.
        view.set(image("quarters.png", 14.0));
        assert!(!is_loaded(&mut view, &mut loader, 1.0));
        assert_eq!(width(&view), Some(10));
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), []);
        assert_eq!(width(&view), Some(14));
        assert_eq!(load(&mut view, &mut loader, &loaded, 2.0), []);
        assert_eq!(width(&view), Some(28));
        // It shrinks, and what's there is enough.
        view.set(image("quarters.png", 5.0));
        assert!(is_loaded(&mut view, &mut loader, 2.0));
        assert_eq!(width(&view), Some(28));
        // The file has no more pixels than these.
        view.set(image("quarters.png", 1000.0));
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), []);
        assert_eq!(width(&view), Some(40));
        assert!(is_loaded(&mut view, &mut loader, 2.0));

        view.set(image("quarters.jpg", 20.0));
        assert_eq!(width(&view), Some(40));
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), LOADED);
        assert_eq!(width(&view), Some(20));
        view.set(image("missing.png", 20.0));
        let events = load(&mut view, &mut loader, &loaded, 1.0);
        assert!(
            matches!(&events[..], [ImageEvent::Started, ImageEvent::Failed(_)]),
            "{events:?}"
        );
        assert_eq!(width(&view), None);
        view.set(Image {
            uri: String::new(),
            ..image("", 20.0)
        });
        assert!(is_loaded(&mut view, &mut loader, 1.0));
        assert_eq!(width(&view), None);
    }
}
