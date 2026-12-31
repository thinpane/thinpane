//! Turns CSS gradients into brushes.

use anyrender::Paint;
use kurbo::{Affine, Point, Size, Vec2};
use peniko::{Color, ColorStop};
use thinpane_runtime::{Gradient, GradientDirection, Length, RadialSize};

use crate::boxes::visible;

/// How many colors approximate a curve between two.
const CURVE_STEPS: usize = 16;

pub fn resolve(length: &Length, available: f64) -> f64 {
    f64::from(length.points) + f64::from(length.fraction) * available
}

/// A brush for an area that starts at the origin, and its transform.
pub fn brush(gradient: &Gradient, area: Size) -> Option<(Paint, Affine)> {
    match gradient.direction {
        GradientDirection::Circle | GradientDirection::Ellipse => radial(gradient, area),
        _ => linear(gradient, area).map(|brush| (brush, Affine::IDENTITY)),
    }
}

fn linear(gradient: &Gradient, area: Size) -> Option<Paint> {
    let Size { width, height } = area;
    let direction = match gradient.direction {
        // Along these, the other two corners get the color in the middle.
        GradientDirection::TopRight => Vec2::new(height, -width),
        GradientDirection::BottomRight => Vec2::new(height, width),
        GradientDirection::TopLeft => Vec2::new(-height, -width),
        GradientDirection::BottomLeft => Vec2::new(-height, width),
        _ => {
            let (sin, cos) = f64::from(gradient.angle).to_radians().sin_cos();
            Vec2::new(sin, -cos)
        }
    }
    .normalize();
    // Just long enough for the corners to get the first and the last color.
    let length = width * direction.x.abs() + height * direction.y.abs();
    let start = area.to_rect().center() - direction * (length / 2.0);

    let mut stops = stops(gradient, length)?;
    let (from, to) = normalize(&mut stops);
    let at = |position: f64| start + direction * (length * position);
    Some(Paint::Gradient(
        peniko::Gradient::new_linear(at(from), at(to)).with_stops(&stops[..]),
    ))
}

fn radial(gradient: &Gradient, area: Size) -> Option<(Paint, Affine)> {
    let center = Point::new(
        resolve(&gradient.center_x, area.width),
        resolve(&gradient.center_y, area.height),
    );
    let radii = radii(gradient, center, area);
    let mut stops = stops(gradient, radii.x)?;
    if radii.x <= 0.0 || radii.y <= 0.0 {
        let color = stops.last()?.color.to_alpha_color();
        return Some((Paint::Solid(color), Affine::IDENTITY));
    }
    cut_before_zero(&mut stops);
    let (_, end) = normalize(&mut stops);
    let brush =
        peniko::Gradient::new_radial(Point::ORIGIN, (end * radii.x) as f32).with_stops(&stops[..]);
    let transform =
        Affine::translate(center.to_vec2()) * Affine::scale_non_uniform(1.0, radii.y / radii.x);
    Some((Paint::Gradient(brush), transform))
}

fn radii(gradient: &Gradient, center: Point, area: Size) -> Vec2 {
    let is_circle = gradient.direction == GradientDirection::Circle;
    let (left, right) = (center.x.abs(), (area.width - center.x).abs());
    let (top, bottom) = (center.y.abs(), (area.height - center.y).abs());
    let closest = Vec2::new(left.min(right), top.min(bottom));
    let farthest = Vec2::new(left.max(right), top.max(bottom));
    // An ellipse through a corner has the proportions of the one that touches the
    // sides. That one passes the corner at the square root of two.
    let corner = |side: Vec2| {
        if is_circle {
            Vec2::new(side.length(), side.length())
        } else {
            side * std::f64::consts::SQRT_2
        }
    };
    let circle = |radius: f64| Vec2::new(radius, radius);
    match gradient.radial_size {
        RadialSize::ClosestSide if is_circle => circle(closest.x.min(closest.y)),
        RadialSize::ClosestSide => closest,
        RadialSize::FarthestSide if is_circle => circle(farthest.x.max(farthest.y)),
        RadialSize::FarthestSide => farthest,
        RadialSize::ClosestCorner => corner(closest),
        RadialSize::Radii => {
            let x = resolve(&gradient.radius_x, area.width);
            let y = resolve(&gradient.radius_y, area.height);
            if is_circle {
                circle(x.max(y))
            } else {
                Vec2::new(x, y)
            }
        }
        _ => corner(farthest),
    }
}

/// The color stops, with positions where 1 is `length`. They may be outside of
/// the gradient, but never go backwards.
fn stops(gradient: &Gradient, length: f64) -> Option<Vec<ColorStop>> {
    let last = gradient.stops.len().checked_sub(1)?;
    let mut positions: Vec<Option<f64>> = Vec::new();
    let mut farthest = f64::NEG_INFINITY;
    for (index, stop) in gradient.stops.iter().enumerate() {
        let position = if stop.has_position {
            let points = f64::from(stop.position.points);
            let points = if length > 0.0 { points / length } else { 0.0 };
            Some(points + f64::from(stop.position.fraction))
        } else if index == 0 {
            Some(0.0)
        } else if index == last {
            Some(1.0)
        } else {
            None
        };
        positions.push(position.map(|position| {
            farthest = farthest.max(position);
            farthest
        }));
    }
    // Stops without a position are spread evenly between those with one.
    let mut before = 0;
    for index in 1..=last {
        let (Some(start), Some(end)) = (positions[before], positions[index]) else {
            continue;
        };
        let step = (end - start) / (index - before) as f64;
        for (count, position) in positions[before..index].iter_mut().enumerate() {
            *position = Some(start + step * count as f64);
        }
        before = index;
    }
    let positions: Vec<f64> = positions.into_iter().flatten().collect();

    let color = |index: usize| visible(gradient.stops[index].color).unwrap_or(Color::TRANSPARENT);
    let mut stops = Vec::new();
    for (index, &position) in positions.iter().enumerate() {
        if !gradient.stops[index].is_hint {
            stops.push(stop(position, color(index)));
        } else if index > 0 && index < last {
            add_curve(
                &mut stops,
                (positions[index - 1], color(index - 1)),
                position,
                (positions[index + 1], color(index + 1)),
            );
        }
    }
    (!stops.is_empty()).then_some(stops)
}

/// Adds colors between two so that they're mixed equally at `middle`.
fn add_curve(stops: &mut Vec<ColorStop>, from: (f64, Color), middle: f64, to: (f64, Color)) {
    let distance = to.0 - from.0;
    if middle <= from.0 {
        stops.push(stop(from.0, to.1));
    } else if middle >= to.0 {
        stops.push(stop(to.0, from.1));
    } else {
        let exponent = 0.5f64.ln() / ((middle - from.0) / distance).ln();
        for step in 1..CURVE_STEPS {
            let part = step as f64 / CURVE_STEPS as f64;
            let color = mix(from.1, to.1, part.powf(exponent));
            stops.push(stop(from.0 + distance * part, color));
        }
    }
}

/// Replaces what's before the center of a radial gradient with the color there.
fn cut_before_zero(stops: &mut Vec<ColorStop>) {
    let Some(inside) = stops.iter().position(|stop| stop.offset >= 0.0) else {
        // All that shows is the last color.
        let color = stops[stops.len() - 1].color.to_alpha_color();
        *stops = vec![stop(0.0, color)];
        return;
    };
    if inside > 0 {
        let (before, after) = (stops[inside - 1], stops[inside]);
        let part = f64::from(-before.offset / (after.offset - before.offset));
        let color = mix(
            before.color.to_alpha_color(),
            after.color.to_alpha_color(),
            part,
        );
        stops.splice(..inside, [stop(0.0, color)]);
    }
}

/// Brushes only take stops from 0 to 1. This returns how far the brush has to
/// reach for them all to fit.
fn normalize(stops: &mut [ColorStop]) -> (f64, f64) {
    let from = stops[0].offset.min(0.0);
    let to = stops[stops.len() - 1].offset.max(1.0);
    for stop in stops {
        stop.offset = (stop.offset - from) / (to - from);
    }
    (from.into(), to.into())
}

fn stop(position: f64, color: Color) -> ColorStop {
    ColorStop {
        offset: position as f32,
        color: color.into(),
    }
}

fn mix(from: Color, to: Color, part: f64) -> Color {
    from.premultiply()
        .lerp_rect(to.premultiply(), part as f32)
        .un_premultiply()
}
