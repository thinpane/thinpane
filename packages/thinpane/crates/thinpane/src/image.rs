use std::sync::Arc;

use anyrender::{AntiAliasing, Paint, PaintScene};
use kurbo::{Affine, Rect};
use peniko::{Extend, Fill, ImageBrushRef, ImageData, ImageSampler};
use thinpane_runtime::{Frame, Image, ImageSource, ResizeMode};

use crate::downloads::Progress;
use crate::{
    image_loader::{Failure, ImageLoader, Loading, Picture, Request},
    visibility::FrameCount,
};

/// What the app is told about an image.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageEvent {
    Started,
    /// While it's downloaded.
    Progressed(Progress),
    /// With where the file is, and its size in pixels.
    Loaded(String, (u32, u32)),
    Failed(Failure),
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
    source: Arc<ImageSource>,
    /// Nothing before it's first set.
    image: Option<Image>,
    /// Stays until the next one is done, so that nothing flickers.
    shown: Option<Arc<Loading>>,
    next: Option<Arc<Loading>>,
    tinted: Option<Tinted>,
    /// Shown until the image is there.
    default: Option<Box<Self>>,
    told: Told,
    /// The last the app was told of.
    progress: Option<Progress>,
}

/// The pixels of an image in another color.
struct Tinted {
    of: Arc<Loading>,
    color: u32,
    pixels: ImageData,
}

impl ImageView {
    pub fn set(&mut self, image: Image) {
        if *self.source != image.source {
            self.source = Arc::new(image.source.clone());
            self.next = None;
            self.told = Told::Nothing;
            self.progress = None;
            if self.source.uri.is_empty() {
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
        if self.told == Told::Nothing && !self.source.uri.is_empty() {
            self.told = Told::Started;
            tell(ImageEvent::Started);
        }
        // Some of it can come with the image itself.
        self.report_progress(&mut tell);
        // Asked for first, so that it's there first.
        let has_default = self.load_default(loader, scale);
        let is_done = self.update(loader, scale);
        if self.is_shown() {
            self.default = None;
        }
        if self.told == Told::Started
            && let Some(result) = self.current().and_then(Loading::result)
        {
            let event = match result {
                Ok(picture) => ImageEvent::Loaded(self.source.uri.clone(), picture.size),
                Err(failure) => ImageEvent::Failed(failure.clone()),
            };
            self.told = Told::Done;
            tell(event);
        }
        is_done && (has_default || self.default.is_none())
    }

    /// Tells the app if more was downloaded.
    pub fn report_progress(&mut self, tell: &mut impl FnMut(ImageEvent)) {
        let next = self.next.as_ref();
        let progress = next.and_then(|next| next.progress());
        if self.told == Told::Started
            && self.progress != progress
            && let Some(progress) = progress
        {
            self.progress = Some(progress);
            tell(ImageEvent::Progressed(progress));
        }
    }

    /// Returns whether there's nothing left to load for it.
    fn load_default(&mut self, loader: &mut ImageLoader, scale: f64) -> bool {
        let needed = self
            .image
            .as_ref()
            .filter(|image| !image.default_source.uri.is_empty());
        let Some(image) = needed.filter(|_| !self.is_shown()) else {
            self.default = None;
            return true;
        };
        let image = Image {
            source: image.default_source.clone(),
            scale: image.default_scale,
            default_source: ImageSource::default(),
            ..image.clone()
        };
        let default = self.default.get_or_insert_default();
        default.set(image);
        default.update(loader, scale)
    }

    fn is_shown(&self) -> bool {
        self.picture().is_some()
    }

    /// What's shown, if it isn't the default.
    pub fn picture(&self) -> Option<&Picture> {
        self.shown.as_ref()?.result()?.ok()
    }

    fn update(&mut self, loader: &mut ImageLoader, scale: f64) -> bool {
        let is_done = self.load_needed(loader, scale);
        self.tint();
        is_done
    }

    fn tint(&mut self) {
        let color = self
            .image
            .as_ref()
            .filter(|image| image.is_tinted)
            .map(|image| image.tint);
        let (Some(color), Some(shown), Some(picture)) = (color, &self.shown, self.picture()) else {
            self.tinted = None;
            return;
        };
        let is_same = |tinted: &Tinted| Arc::ptr_eq(&tinted.of, shown) && tinted.color == color;
        if !self.tinted.as_ref().is_some_and(is_same) {
            self.tinted = Some(Tinted {
                of: shown.clone(),
                color,
                pixels: thinpane_images::tint(&picture.pixels, color),
            });
        }
    }

    /// What's shown, unless it's still the image before.
    fn current(&self) -> Option<&Loading> {
        let shown = self.shown.as_deref();
        shown.filter(|shown| shown.request.source == self.source)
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
            let Some(request) = self.request(scale) else {
                return true;
            };
            if !self.needs_load(&request) {
                return true;
            }
            self.next = Some(loader.load(request));
        }
    }

    fn needs_load(&self, request: &Request) -> bool {
        if self.source.uri.is_empty() {
            return false;
        }
        let Some(shown) = self.current() else {
            return true;
        };
        // One that failed isn't tried again.
        let Some(Ok(picture)) = shown.result() else {
            return false;
        };
        // A blurred one can't be used at other sizes.
        if request.blur != shown.request.blur || request.blur != 0 {
            return *request != shown.request;
        }
        let place = request.placing.place(picture.size);
        let is_too_small = |shown: u32, decoded: u32, whole: u32| decoded < shown.min(whole);
        is_too_small(place.width, picture.pixels.width, picture.size.0)
            || is_too_small(place.height, picture.pixels.height, picture.size.1)
    }

    fn request(&self, scale: f64) -> Option<Request> {
        let blur = self.image.as_ref()?.blur * scale as f32;
        Some(Request {
            source: self.source.clone(),
            placing: self.placing(scale)?,
            blur: if blur > 0.0 { blur.to_bits() } else { 0 },
        })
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

    /// Has to be called in each frame that would show it, so that it's loaded before others.
    /// `frames` are the window's.
    pub fn see(&self, frames: &FrameCount) {
        if let Some(next) = &self.next {
            next.see(frames);
        }
    }

    /// `frames` are the window's.
    pub fn draw(
        &self,
        scene: &mut impl PaintScene,
        transform: Affine,
        scale: f64,
        frames: &FrameCount,
    ) {
        self.see(frames);
        let Some(picture) = self.picture() else {
            if let Some(default) = &self.default {
                default.draw(scene, transform, scale, frames);
            }
            return;
        };
        let Some(placing) = self.placing(scale) else {
            return;
        };
        let place = placing.place(picture.size);
        let (width, height) = placing.area;
        let area = Rect::new(0.0, 0.0, width.into(), height.into());
        let tinted = self.tinted.as_ref().map(|tinted| &tinted.pixels);
        let pixels = tinted.unwrap_or(&picture.pixels);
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

    use thinpane_runtime::Blobs;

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

    fn source(uri: String) -> ImageSource {
        ImageSource {
            uri,
            ..ImageSource::default()
        }
    }

    fn image(name: &str, width: f32) -> Image {
        let files = concat!(env!("CARGO_MANIFEST_DIR"), "/../images/tests/files");
        Image {
            source: source(format!("{files}/{name}")),
            scale: 1.0,
            resize_mode: ResizeMode::Cover,
            area: Frame {
                x: 0.0,
                y: 0.0,
                width,
                height: width / 2.0,
            },
            blur: 0.0,
            is_tinted: false,
            tint: 0,
            default_source: ImageSource::default(),
            default_scale: 1.0,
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
        Some(view.picture()?.pixels.width)
    }

    #[test]
    fn loads_larger_images_when_needed() {
        let events = |name| {
            let Image { source, .. } = image(name, 0.0);
            [
                ImageEvent::Started,
                ImageEvent::Loaded(source.uri, (40, 20)),
            ]
        };
        let (mut loader, loaded) = loader();
        let mut view = ImageView::default();
        assert!(is_loaded(&mut view, &mut loader, 1.0));

        view.set(image("quarters.png", 10.0));
        assert_eq!(
            load(&mut view, &mut loader, &loaded, 1.0),
            events("quarters.png")
        );
        assert_eq!(width(&view), Some(10));
        // It grows, and the old one stays meanwhile.
        view.set(image("quarters.png", 14.0));
        // The decoder can be faster than this thread.
        if !is_loaded(&mut view, &mut loader, 1.0) {
            assert_eq!(width(&view), Some(10));
        }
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
        assert_eq!(
            load(&mut view, &mut loader, &loaded, 1.0),
            events("quarters.jpg")
        );
        assert_eq!(width(&view), Some(20));
        view.set(image("missing.png", 20.0));
        let events = load(&mut view, &mut loader, &loaded, 1.0);
        assert!(
            matches!(&events[..], [ImageEvent::Started, ImageEvent::Failed(_)]),
            "{events:?}"
        );
        assert_eq!(width(&view), None);
        view.set(Image {
            source: ImageSource::default(),
            ..image("", 20.0)
        });
        assert!(is_loaded(&mut view, &mut loader, 1.0));
        assert_eq!(width(&view), None);
    }

    fn loader() -> (ImageLoader, Receiver<()>) {
        let (sender, loaded) = channel();
        let loader = ImageLoader::new(Arc::default(), Blobs::default(), None, move |_| {
            let _ = sender.send(());
        });
        (loader, loaded)
    }

    #[test]
    fn blurs_again_for_each_size() {
        let (mut loader, loaded) = loader();
        let blurred = |width| Image {
            blur: 2.0,
            ..image("quarters.png", width)
        };
        let mut view = ImageView::default();
        view.set(image("quarters.png", 20.0));
        load(&mut view, &mut loader, &loaded, 1.0);
        let sharp = view.shown.clone().unwrap();
        view.set(blurred(20.0));
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), []);
        assert_ne!(
            view.picture().unwrap().pixels.data.data(),
            sharp.result().unwrap().unwrap().pixels.data.data()
        );
        assert!(is_loaded(&mut view, &mut loader, 1.0));
        view.set(blurred(10.0));
        load(&mut view, &mut loader, &loaded, 1.0);
        assert_eq!(width(&view), Some(10));
        view.set(image("quarters.png", 20.0));
        load(&mut view, &mut loader, &loaded, 1.0);
        assert_eq!(view.shown.unwrap().request, sharp.request);
    }

    #[test]
    fn tints_without_loading_again() {
        let (mut loader, loaded) = loader();
        let mut view = ImageView::default();
        view.set(image("quarters.png", 20.0));
        load(&mut view, &mut loader, &loaded, 1.0);
        for color in [0xff01_0203, 0xff04_0506] {
            view.set(Image {
                is_tinted: true,
                tint: color,
                ..image("quarters.png", 20.0)
            });
            assert!(is_loaded(&mut view, &mut loader, 1.0));
            let [_, red, green, blue] = color.to_be_bytes();
            let pixels = &view.tinted.as_ref().unwrap().pixels;
            assert_eq!(pixels.data.data()[..4], [red, green, blue, 255]);
        }
        view.set(image("quarters.png", 20.0));
        assert!(is_loaded(&mut view, &mut loader, 1.0));
        assert!(view.tinted.is_none());
    }

    #[test]
    fn shows_the_default_until_the_image_is_there() {
        let (mut loader, loaded) = loader();
        let with_default = |name| Image {
            default_source: image("quarters.png", 20.0).source,
            ..image(name, 20.0)
        };
        let default_width = |view: &ImageView| width(view.default.as_ref()?);
        let mut view = ImageView::default();
        view.set(with_default("missing.png"));
        // The app is only told about the image itself.
        let events = load(&mut view, &mut loader, &loaded, 1.0);
        assert!(
            matches!(&events[..], [ImageEvent::Started, ImageEvent::Failed(_)]),
            "{events:?}"
        );
        assert_eq!((width(&view), default_width(&view)), (None, Some(20)));

        view.set(with_default("quarters.jpg"));
        load(&mut view, &mut loader, &loaded, 1.0);
        assert_eq!(width(&view), Some(20));
        assert!(view.default.is_none());

        view.set(Image {
            source: ImageSource::default(),
            ..with_default("")
        });
        assert_eq!(load(&mut view, &mut loader, &loaded, 1.0), []);
        assert_eq!((width(&view), default_width(&view)), (None, Some(20)));
    }
}
