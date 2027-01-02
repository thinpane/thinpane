//! Draws a view's own box: its shadows, background, border and outline.

use anyrender::{
    AntiAliasing, BoxShadowKind, NonUniformRoundedRect, NonUniformRoundedRectRadii, PaintScene,
};
use kurbo::{Affine, BezPath, Cap, Point, Rect, Shape, Size, Stroke, StrokeOpts, Vec2};
use peniko::{Color, Fill};
use thinpane_runtime::{
    Background, BorderStyle, BoxShadow, CornerRadii, CornerRadius, EdgeColors, Edges, Length,
    Outline, Repeat, ViewData,
};

use crate::{gradient, tree::size};

/// How finely curves are followed, in logical pixels.
const TOLERANCE: f64 = 0.1;

pub fn draw(data: &ViewData, scene: &mut impl PaintScene, transform: Affine) {
    let frame = frame(data);
    let background = visible(data.background_color);
    // Under a solid background, shadows don't have to stop at its edge, where a
    // faint line could show.
    let is_solid = background.is_some_and(|color| color.components[3] == 1.0);
    draw_shadows(
        data.shadows.iter().filter(|shadow| !shadow.inset),
        &frame,
        if is_solid {
            BoxShadowKind::OutsetUnclipped
        } else {
            BoxShadowKind::Outset
        },
        scene,
        transform,
    );
    if let Some(color) = background {
        scene.fill(
            Fill::NonZero,
            transform,
            color,
            None,
            &frame,
            AntiAliasing::Enabled,
        );
    }
    for background in data.backgrounds.iter().rev() {
        draw_background(background, &frame, inside(data).rect, scene, transform);
    }
    draw_shadows(
        data.shadows.iter().filter(|shadow| shadow.inset),
        &inside(data),
        BoxShadowKind::Inset,
        scene,
        transform,
    );
    Border {
        outer: frame,
        widths: data.border_widths,
        colors: data.border_colors,
        style: data.border_style,
    }
    .draw(scene, transform);
    draw_outline(&data.outline, &frame, scene, transform);
}

/// Everything `draw` can touch.
pub fn bounds(data: &ViewData) -> Rect {
    let frame = size(data).to_rect();
    let mut bounds = frame;
    for shadow in data.shadows.iter().filter(|shadow| !shadow.inset) {
        // Blurs fade out within three standard deviations.
        let reach = f64::from(shadow.spread) + 1.5 * f64::from(shadow.blur);
        let offset = Vec2::new(shadow.x.into(), shadow.y.into());
        bounds = bounds.union(frame.inflate(reach, reach) + offset);
    }
    let outline = f64::from(data.outline.offset + data.outline.width).max(0.0);
    bounds.union(frame.inflate(outline, outline))
}

/// The inside of a view's border, where its content goes.
pub fn inside(data: &ViewData) -> NonUniformRoundedRect {
    inset(&frame(data), &data.border_widths)
}

/// Everywhere a view can be touched, and maybe a bit more at its corners.
pub fn touchable(data: &ViewData) -> Rect {
    grow(size(data).to_rect(), &data.hit_slop)
}

/// Whether a view can be touched at a point: where it's drawn, or in a larger
/// area if it says so.
pub fn is_touchable(data: &ViewData, point: Point) -> bool {
    let slop = &data.hit_slop;
    let outwards = Edges {
        left: -slop.left,
        top: -slop.top,
        right: -slop.right,
        bottom: -slop.bottom,
    };
    inset(&frame(data), &outwards).contains(point)
}

fn grow(rect: Rect, edges: &Edges) -> Rect {
    Rect::new(
        rect.x0 - f64::from(edges.left),
        rect.y0 - f64::from(edges.top),
        rect.x1 + f64::from(edges.right),
        rect.y1 + f64::from(edges.bottom),
    )
}

/// A view's own box, with its round corners.
pub fn frame(data: &ViewData) -> NonUniformRoundedRect {
    NonUniformRoundedRect::new(size(data).to_rect(), radii(&data.corner_radii))
}

/// Marks the view the keyboard goes to. Two colors show on any background, and what's
/// inside the frame isn't cut off by the views around it.
pub fn draw_focus(data: &ViewData, scene: &mut impl PaintScene, transform: Affine) {
    let frame = frame(data);
    for (width, offset, color) in [(2.0, -2.0, 0xff1a_73e8), (1.0, -3.0, 0xffff_ffff)] {
        let outline = Outline {
            width,
            offset,
            color,
            style: BorderStyle::Solid,
        };
        draw_outline(&outline, &frame, scene, transform);
    }
}

fn draw_shadows<'a>(
    shadows: impl DoubleEndedIterator<Item = &'a BoxShadow>,
    shape: &NonUniformRoundedRect,
    kind: BoxShadowKind,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    // The first is in front.
    for shadow in shadows.rev() {
        if let Some(color) = visible(shadow.color) {
            scene.draw_box_shadow(
                transform,
                shape,
                Vec2::new(shadow.x.into(), shadow.y.into()),
                shadow.spread.into(),
                // As CSS defines it.
                f64::from(shadow.blur) / 2.0,
                color,
                kind,
            );
        }
    }
}

/// Fills a view with a gradient, which is placed relative to `area`.
fn draw_background(
    background: &Background,
    frame: &NonUniformRoundedRect,
    area: Rect,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    let (width, height) = (area.width(), area.height());
    let columns = Tiles::new(
        (frame.rect.x0, frame.rect.x1),
        (area.x0, width),
        gradient::resolve(&background.width, width),
        &background.x,
        background.repeat_x,
    );
    let rows = Tiles::new(
        (frame.rect.y0, frame.rect.y1),
        (area.y0, height),
        gradient::resolve(&background.height, height),
        &background.y,
        background.repeat_y,
    );
    let size = Size::new(columns.size, rows.size);
    if size.is_zero_area() {
        return;
    }
    let Some((brush, brush_transform)) = gradient::brush(&background.gradient, size) else {
        return;
    };

    let tile = Rect::from_origin_size((columns.first, rows.first), size);
    if tile.contains_rect(frame.rect) {
        let brush_transform = Affine::translate(tile.origin().to_vec2()) * brush_transform;
        scene.fill(
            Fill::NonZero,
            transform,
            &brush,
            Some(brush_transform),
            frame,
            AntiAliasing::Enabled,
        );
        return;
    }

    scene.push_clip_layer(Fill::NonZero, transform, frame);
    for x in columns.positions() {
        for y in rows.positions() {
            let origin = Vec2::new(x, y);
            scene.fill(
                Fill::NonZero,
                transform,
                &brush,
                Some(Affine::translate(origin) * brush_transform),
                &thinpane_text::to_whole_pixels(size.to_rect() + origin, transform),
                // Smooth edges would show between them.
                AntiAliasing::Disabled,
            );
        }
    }
    scene.pop_layer();
}

/// Where a background is repeated, in one direction.
struct Tiles {
    first: f64,
    step: f64,
    count: usize,
    size: f64,
}

impl Tiles {
    /// `painted` is where it starts and ends, and `area` the start and the length
    /// of what it's placed in.
    fn new(
        painted: (f64, f64),
        area: (f64, f64),
        mut size: f64,
        position: &Length,
        repeat: Repeat,
    ) -> Self {
        let (start, length) = area;
        if size <= 0.0 || length <= 0.0 {
            return Self {
                first: start,
                step: 0.0,
                count: 0,
                size: 0.0,
            };
        }
        // A hair less than a whole number of them still counts as that.
        let fitting = (length / size + 1e-6).floor();
        if repeat == Repeat::Round {
            size = length / (length / size).round().max(1.0);
        }
        let position = start + gradient::resolve(position, length - size);
        let (anchor, step) = match repeat {
            Repeat::Space if fitting >= 2.0 => {
                (start, size + (length - fitting * size) / (fitting - 1.0))
            }
            Repeat::Repeat | Repeat::Round => (position, size),
            _ => {
                return Self {
                    first: position,
                    step: 0.0,
                    count: 1,
                    size,
                };
            }
        };
        let before = ((anchor - painted.0) / step - 1e-6).ceil();
        let first = anchor - before * step;
        Self {
            first,
            step,
            count: ((painted.1 - first) / step - 1e-6).ceil().max(0.0) as usize,
            size,
        }
    }

    fn positions(&self) -> impl Iterator<Item = f64> {
        (0..self.count).map(|index| self.first + index as f64 * self.step)
    }
}

fn draw_outline(
    outline: &Outline,
    frame: &NonUniformRoundedRect,
    scene: &mut impl PaintScene,
    transform: Affine,
) {
    let Outline {
        width,
        offset,
        color,
        style,
    } = *outline;
    let same = |length| Edges {
        left: length,
        top: length,
        right: length,
        bottom: length,
    };
    Border {
        outer: inset(frame, &same(-offset - width)),
        widths: same(width),
        colors: EdgeColors {
            left: color,
            top: color,
            right: color,
            bottom: color,
        },
        style,
    }
    .draw(scene, transform);
}

struct Border {
    outer: NonUniformRoundedRect,
    widths: Edges,
    colors: EdgeColors,
    style: BorderStyle,
}

impl Border {
    fn draw(&self, scene: &mut impl PaintScene, transform: Affine) {
        let sides = self.sides();
        // Sides with no width don't matter.
        let mut seen = sides.iter().filter(|side| side.width > 0.0);
        let Some(first) = seen.next() else {
            return;
        };
        let same_color = seen.clone().all(|side| side.color == first.color);
        let same_width = sides.iter().all(|side| side.width == first.width);
        let is_sharp = self.outer.as_rect().is_some();

        let (rule, shape) = if self.style == BorderStyle::Solid {
            (Fill::EvenOdd, self.ring())
        } else if is_sharp {
            (Fill::NonZero, self.dashes(&sides))
        } else if same_width {
            (Fill::NonZero, self.curved_dashes(first.width, first.width))
        } else {
            self.draw_uneven_dashes(&sides, scene, transform);
            return;
        };
        if same_color {
            if let Some(color) = visible(first.color) {
                scene.fill(rule, transform, color, None, &shape, AntiAliasing::Enabled);
            }
            return;
        }
        scene.push_clip_layer(rule, transform, &shape);
        for side in &sides {
            if let Some(color) = visible(side.color) {
                // The sides meet inside the border, where smooth edges would let
                // the background through.
                scene.fill(
                    Fill::NonZero,
                    transform,
                    color,
                    None,
                    &side.area(),
                    AntiAliasing::Disabled,
                );
            }
        }
        scene.pop_layer();
    }

    /// Dashes along each side. Every side starts and ends with one, so that the
    /// corners are filled.
    fn dashes(&self, sides: &[Side; 4]) -> BezPath {
        let mut dashes = BezPath::new();
        for side in sides.iter().filter(|side| side.width > 0.0) {
            let along = side.end - side.start;
            let count = (along.length() / self.dash(side.width) + 1.0) / 2.0;
            let count = count.round().max(1.0);
            let dash = along / (count * 2.0 - 1.0);
            for index in 0..count as usize {
                let start = side.start + dash * (index as f64 * 2.0);
                let dash = Rect::from_points(start, start + dash + side.inwards * side.width);
                dashes.extend(dash.path_elements(TOLERANCE));
            }
        }
        dashes
    }

    /// A whole number of dashes around the view, as long as they are for a side
    /// that's `width` wide.
    fn curved_dashes(&self, width: f64, line_width: f64) -> BezPath {
        let half = |width: f32| f64::from(width) / 2.0;
        let center = inset_by(
            &self.outer,
            half(self.widths.left),
            half(self.widths.top),
            half(self.widths.right),
            half(self.widths.bottom),
        );
        let length = center.perimeter(TOLERANCE);
        let count = (length / self.dash(width) / 2.0).round().max(1.0);
        let dash = length / count / 2.0;
        let style = Stroke::new(line_width)
            .with_caps(Cap::Butt)
            .with_dashes(0.0, [dash, dash]);
        kurbo::stroke(
            center.path_elements(TOLERANCE),
            &style,
            &StrokeOpts::default(),
            TOLERANCE,
        )
    }

    /// Each side has dashes of its own, cut off where the next side starts, as in
    /// browsers.
    fn draw_uneven_dashes(
        &self,
        sides: &[Side; 4],
        scene: &mut impl PaintScene,
        transform: Affine,
    ) {
        let widest = sides.iter().map(|side| side.width).fold(0.0, f64::max);
        scene.push_clip_layer(Fill::EvenOdd, transform, &self.ring());
        for side in sides.iter().filter(|side| side.width > 0.0) {
            if let Some(color) = visible(side.color) {
                scene.push_clip_layer(Fill::NonZero, transform, &side.area());
                scene.fill(
                    Fill::NonZero,
                    transform,
                    color,
                    None,
                    &self.curved_dashes(side.width, widest),
                    AntiAliasing::Enabled,
                );
                scene.pop_layer();
            }
        }
        scene.pop_layer();
    }

    /// How long dashes are, and the spaces between them.
    fn dash(&self, width: f64) -> f64 {
        match self.style {
            BorderStyle::Dashed => width * 3.0,
            _ => width,
        }
    }

    /// The border's shape, to be filled with the even-odd rule.
    fn ring(&self) -> BezPath {
        let mut ring = self.outer.to_path(TOLERANCE);
        let inner = inset(&self.outer, &self.widths);
        if inner.rect.area() > 0.0 {
            ring.extend(inner.path_elements(TOLERANCE));
        }
        ring
    }

    /// Clockwise from the top.
    fn sides(&self) -> [Side; 4] {
        let Rect { x0, y0, x1, y1 } = self.outer.rect;
        let [left, top, right, bottom] = [
            self.widths.left,
            self.widths.top,
            self.widths.right,
            self.widths.bottom,
        ]
        .map(f64::from);

        // The line between two sides goes from the corner of the frame through
        // that of the border's inside. Following all four until two of them meet
        // divides the whole frame, wherever the curves are.
        let reach = |length: f64, widths: f64| {
            if widths > 0.0 {
                length / widths
            } else {
                f64::INFINITY
            }
        };
        let reach = reach(x1 - x0, left + right).min(reach(y1 - y0, top + bottom));
        let reach = if reach.is_finite() { reach } else { 0.0 };
        let corners = [
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ];
        let meeting = [
            corners[0] + Vec2::new(left, top) * reach,
            corners[1] + Vec2::new(-right, top) * reach,
            corners[2] + Vec2::new(-right, -bottom) * reach,
            corners[3] + Vec2::new(left, -bottom) * reach,
        ];
        let side = |index: usize, width: f64, color: u32, inwards: Vec2| {
            let next = (index + 1) % 4;
            Side {
                width,
                color,
                area: [corners[index], corners[next], meeting[next], meeting[index]],
                start: corners[index],
                end: corners[next],
                inwards,
            }
        };
        let colors = &self.colors;
        [
            side(0, top, colors.top, Vec2::new(0.0, 1.0)),
            side(1, right, colors.right, Vec2::new(-1.0, 0.0)),
            side(2, bottom, colors.bottom, Vec2::new(0.0, -1.0)),
            side(3, left, colors.left, Vec2::new(1.0, 0.0)),
        ]
    }
}

struct Side {
    width: f64,
    color: u32,
    /// The corners of the part of the frame that belongs to it.
    area: [Point; 4],
    /// Its outer corners.
    start: Point,
    end: Point,
    /// The direction towards the view.
    inwards: Vec2,
}

impl Side {
    /// Most borders don't need it, so it's only made for those that do.
    fn area(&self) -> BezPath {
        let [first, rest @ ..] = self.area;
        let mut area = BezPath::new();
        area.move_to(first);
        for point in rest {
            area.line_to(point);
        }
        area.close_path();
        area
    }
}

/// The color, unless it's transparent.
pub fn visible(argb: u32) -> Option<Color> {
    let [a, r, g, b] = argb.to_be_bytes();
    (a > 0).then(|| Color::from_rgba8(r, g, b, a))
}

fn radii(radii: &CornerRadii) -> NonUniformRoundedRectRadii {
    let radius = |radius: CornerRadius| Vec2::new(radius.horizontal.into(), radius.vertical.into());
    NonUniformRoundedRectRadii {
        top_left: radius(radii.top_left),
        top_right: radius(radii.top_right),
        bottom_right: radius(radii.bottom_right),
        bottom_left: radius(radii.bottom_left),
    }
}

fn inset(outer: &NonUniformRoundedRect, edges: &Edges) -> NonUniformRoundedRect {
    inset_by(
        outer,
        edges.left.into(),
        edges.top.into(),
        edges.right.into(),
        edges.bottom.into(),
    )
}

/// Moves each side inwards, or outwards if it's negative, and bends the corners
/// to stay parallel. Sharp ones stay sharp.
fn inset_by(
    outer: &NonUniformRoundedRect,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> NonUniformRoundedRect {
    let Rect { x0, y0, x1, y1 } = outer.rect;
    let (x0, y0) = (x0 + left, y0 + top);
    let rect = Rect::new(x0, y0, (x1 - right).max(x0), (y1 - bottom).max(y0));
    let radius = |radius: Vec2, x: f64, y: f64| {
        if radius.x <= 0.0 || radius.y <= 0.0 {
            Vec2::ZERO
        } else {
            Vec2::new((radius.x - x).max(0.0), (radius.y - y).max(0.0))
        }
    };
    let radii = NonUniformRoundedRectRadii {
        top_left: radius(outer.radii.top_left, left, top),
        top_right: radius(outer.radii.top_right, right, top),
        bottom_right: radius(outer.radii.bottom_right, right, bottom),
        bottom_left: radius(outer.radii.bottom_left, left, bottom),
    };
    NonUniformRoundedRect::new(rect, radii)
}
