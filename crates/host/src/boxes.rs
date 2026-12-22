//! Draws a view's own box: its background, border and outline.

use anyrender::{AntiAliasing, NonUniformRoundedRect, NonUniformRoundedRectRadii, PaintScene};
use kurbo::{Affine, BezPath, Cap, Point, Rect, Shape, Stroke, Vec2};
use peniko::{Color, Fill};
use runtime::{BorderStyle, CornerRadii, CornerRadius, EdgeColors, Edges, Outline, ViewData};

use crate::tree::size;

/// How finely curves are followed, in logical pixels.
const TOLERANCE: f64 = 0.1;

pub fn draw(data: &ViewData, scene: &mut impl PaintScene, transform: Affine) {
    let frame = frame(data);
    if let Some(color) = visible(data.background_color) {
        scene.fill(
            Fill::NonZero,
            transform,
            color,
            None,
            &frame,
            AntiAliasing::Enabled,
        );
    }
    Border {
        outer: frame,
        widths: data.border_widths,
        colors: data.border_colors,
        style: data.border_style,
    }
    .draw(scene, transform);
    draw_outline(&data.outline, &frame, scene, transform);
}

/// The inside of a view's border, where its content goes.
pub fn inside(data: &ViewData) -> NonUniformRoundedRect {
    inset(&frame(data), &data.border_widths)
}

fn frame(data: &ViewData) -> NonUniformRoundedRect {
    NonUniformRoundedRect::new(size(data).to_rect(), radii(&data.corner_radii))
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
        } else if same_color && same_width {
            self.draw_curved_dashes(first, scene, transform);
            return;
        } else {
            // Dashes can't follow a curve where the width or the color changes.
            // Android draws a solid border then too.
            (Fill::EvenOdd, self.ring())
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
                    &side.area,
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

    /// Draws one line around the view, with a whole number of dashes.
    fn draw_curved_dashes(&self, side: &Side, scene: &mut impl PaintScene, transform: Affine) {
        let Some(color) = visible(side.color) else {
            return;
        };
        let half = side.width / 2.0;
        let center = inset_by(&self.outer, half, half, half, half).to_path(TOLERANCE);
        let length = center.perimeter(TOLERANCE);
        let count = (length / self.dash(side.width) / 2.0).round().max(1.0);
        let dash = length / count / 2.0;
        let style = Stroke::new(side.width)
            .with_caps(Cap::Butt)
            .with_dashes(0.0, [dash, dash]);
        scene.stroke(
            &style,
            transform,
            color,
            None,
            &center,
            AntiAliasing::Enabled,
        );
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
            let mut area = BezPath::new();
            area.move_to(corners[index]);
            area.line_to(corners[next]);
            area.line_to(meeting[next]);
            area.line_to(meeting[index]);
            area.close_path();
            Side {
                width,
                color,
                area,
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
    /// The part of the frame that belongs to it.
    area: BezPath,
    /// Its outer corners.
    start: Point,
    end: Point,
    /// The direction towards the view.
    inwards: Vec2,
}

/// The color, unless it's transparent.
fn visible(argb: u32) -> Option<Color> {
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
