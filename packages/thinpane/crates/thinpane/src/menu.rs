//! The menu that the right mouse button opens in a `TextInput`, or a `Text` that can be
//! selected. A field keeps the focus meanwhile, so the app hears nothing of it.

use accesskit::{Action, Node, NodeId, Role};
use anyrender::{
    AntiAliasing, BoxShadowKind, NonUniformRoundedRect, NonUniformRoundedRectRadii, PaintScene,
};
use kurbo::{Affine, Point, Rect, RoundedRect, Size, Stroke, Vec2};
use peniko::{Color, Fill};
use thinpane_runtime::TextContext;
use thinpane_text::{Style, TextLayout};
use winit::keyboard::{Key, NamedKey};

use crate::{keys::Edit, words::WORDS};

const FONT_SIZE: f32 = 14.0;
/// Between the menu's edge and its items.
const MARGIN: f64 = 6.0;
/// Between an item's edge and its name.
const PADDING: Vec2 = Vec2::new(12.0, 6.0);
const MIN_WIDTH: f64 = 140.0;
const RADIUS: f64 = 10.0;

/// The menu's node for assistive tools. Its items follow. None of them look like those for
/// views, see `text_runs`.
const MENU: u64 = (1 << 62) | 0xffff_0000;

struct Colors {
    menu: Color,
    edge: Color,
    text: Color,
    highlight: Color,
}

const LIGHT: Colors = Colors {
    menu: Color::from_rgb8(0xff, 0xff, 0xff),
    edge: Color::from_rgba8(0, 0, 0, 0x20),
    text: Color::from_rgb8(0x20, 0x20, 0x20),
    highlight: Color::from_rgb8(0xe4, 0xe4, 0xe4),
};

const DARK: Colors = Colors {
    menu: Color::from_rgb8(0x30, 0x30, 0x30),
    edge: Color::from_rgba8(0xff, 0xff, 0xff, 0x20),
    text: Color::from_rgb8(0xff, 0xff, 0xff),
    highlight: Color::from_rgb8(0x50, 0x50, 0x50),
};

/// How much of the text's color items have that do nothing now.
const DISABLED_OPACITY: f32 = 0.4;

/// What can be done with a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub cuts: bool,
    pub pastes: bool,
    pub copies: bool,
    pub selects: bool,
}

/// How menus look now.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub is_dark: bool,
    /// How much larger than usual the user wants text.
    pub font_scale: f32,
    /// How many physical pixels a logical one is.
    pub scale: f64,
    /// Whether it goes from right to left.
    pub is_mirrored: bool,
}

pub struct Menu {
    /// The view with the text it's for.
    pub text: i32,
    items: Vec<Item>,
    /// By its index. It's always one that does something.
    highlighted: Option<usize>,
    area: Rect,
    row: f64,
    colors: &'static Colors,
    is_mirrored: bool,
    /// Where the mouse went since it opened, if it did and is still in the window.
    pub mouse: Option<Point>,
}

struct Item {
    name: &'static str,
    edit: Edit,
    is_enabled: bool,
    label: TextLayout,
}

/// What a key does in the menu.
#[derive(Debug, PartialEq)]
pub enum Pressed {
    Nothing,
    Close,
    Pick(Edit),
}

impl Menu {
    /// Opens next to a point in the window, wherever there's space for it.
    pub fn new(
        text: i32,
        at: Point,
        window: Size,
        offer: Offer,
        context: &TextContext,
        look: Look,
    ) -> Self {
        let colors = if look.is_dark { &DARK } else { &LIGHT };
        let items = [
            (WORDS.cut, Edit::Cut, offer.copies),
            (WORDS.copy, Edit::Copy, offer.copies),
            // Only other apps know whether there's something to paste.
            (WORDS.paste, Edit::Paste, true),
            (WORDS.select_all, Edit::SelectAll, offer.selects),
        ];
        let items = items.into_iter().filter(|(_, edit, _)| match edit {
            Edit::Cut => offer.cuts,
            Edit::Paste => offer.pastes,
            _ => true,
        });
        let items: Vec<_> = items
            .map(|(name, edit, is_enabled)| {
                let opacity = if is_enabled { 1.0 } else { DISABLED_OPACITY };
                let style = Style {
                    font_size: FONT_SIZE * look.font_scale,
                    color: colors.text.multiply_alpha(opacity),
                    ..Style::default()
                };
                Item {
                    name,
                    edit,
                    is_enabled,
                    label: context.layout_text(name, style, f32::INFINITY, look.scale as f32),
                }
            })
            .collect();

        let largest = |length: fn(&TextLayout) -> f32| {
            let lengths = items.iter().map(|item| f64::from(length(&item.label)));
            lengths.fold(0.0, f64::max)
        };
        let row = largest(TextLayout::height) + 2.0 * PADDING.y;
        let width = (largest(TextLayout::width) + 2.0 * PADDING.x).max(MIN_WIDTH);
        let size = Size::new(width, row * items.len() as f64) + Size::new(MARGIN, MARGIN) * 2.0;
        let x = if look.is_mirrored {
            // The same from the other side.
            window.width - size.width - place(window.width - at.x, size.width, window.width)
        } else {
            place(at.x, size.width, window.width)
        };
        let origin = Point::new(x, place(at.y, size.height, window.height));
        // On whole pixels, so that it's sharp.
        let origin = (origin.to_vec2() * look.scale).round() / look.scale;
        Self {
            text,
            items,
            highlighted: None,
            area: Rect::from_origin_size(origin.to_point(), size),
            row,
            colors,
            is_mirrored: look.is_mirrored,
            mouse: None,
        }
    }

    pub fn contains(&self, point: Point) -> bool {
        self.area.contains(point)
    }

    /// Highlights what's under the mouse. Returns whether that's something else now.
    pub fn move_mouse(&mut self, to: Option<Point>) -> bool {
        self.mouse = to;
        let item = to.and_then(|point| self.item_at(point));
        let is_new = item != self.highlighted;
        self.highlighted = item;
        is_new
    }

    /// What the item at a point does.
    pub fn pick_at(&self, point: Point) -> Option<Edit> {
        Some(self.items[self.item_at(point)?].edit.clone())
    }

    fn item_at(&self, point: Point) -> Option<usize> {
        (0..self.items.len())
            .find(|index| self.items[*index].is_enabled && self.item_area(*index).contains(point))
    }

    /// In the window.
    fn item_area(&self, index: usize) -> Rect {
        let inside = self.area.inset(-MARGIN);
        let y = inside.y0 + index as f64 * self.row;
        Rect::new(inside.x0, y, inside.x1, y + self.row)
    }

    pub fn press_key(&mut self, key: &Key) -> Pressed {
        match key.as_ref() {
            Key::Named(NamedKey::ArrowDown) => self.highlight_next(false),
            Key::Named(NamedKey::ArrowUp) => self.highlight_next(true),
            Key::Named(NamedKey::Home) => self.highlight_first(),
            Key::Named(NamedKey::End) => {
                self.highlighted = None;
                self.highlight_next(true);
            }
            Key::Named(NamedKey::Escape) => return Pressed::Close,
            Key::Named(NamedKey::Enter) | Key::Character(" ") => {
                if let Some(index) = self.highlighted {
                    return Pressed::Pick(self.items[index].edit.clone());
                }
            }
            _ => {}
        }
        Pressed::Nothing
    }

    pub fn highlight_first(&mut self) {
        self.highlighted = None;
        self.highlight_next(false);
    }

    /// After the last one comes the first.
    fn highlight_next(&mut self, is_backwards: bool) {
        let count = self.items.len();
        let start = self
            .highlighted
            .unwrap_or(if is_backwards { 0 } else { count - 1 });
        let step = if is_backwards { count - 1 } else { 1 };
        let mut others = (1..=count).map(|steps| (start + steps * step) % count);
        self.highlighted = others.find(|index| self.items[*index].is_enabled);
    }

    /// Draws it in the window.
    pub fn draw(&self, scene: &mut impl PaintScene, transform: Affine) {
        let smooth = AntiAliasing::Enabled;
        let corner = Vec2::new(RADIUS, RADIUS);
        let radii = NonUniformRoundedRectRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        };
        let frame = NonUniformRoundedRect::new(self.area, radii);
        let shadow = Color::from_rgba8(0, 0, 0, 0x40);
        scene.draw_box_shadow(
            transform,
            &frame,
            Vec2::new(0.0, 4.0),
            0.0,
            8.0,
            shadow,
            BoxShadowKind::OutsetUnclipped,
        );
        scene.fill(
            Fill::NonZero,
            transform,
            self.colors.menu,
            None,
            &frame,
            smooth,
        );
        let edge = RoundedRect::from_rect(self.area.inset(-0.5), RADIUS - 0.5);
        let line = Stroke::new(1.0);
        scene.stroke(&line, transform, self.colors.edge, None, &edge, smooth);
        for (index, item) in self.items.iter().enumerate() {
            let area = self.item_area(index);
            if self.highlighted == Some(index) {
                let shape = RoundedRect::from_rect(area, RADIUS - MARGIN + 2.0);
                let color = self.colors.highlight;
                scene.fill(Fill::NonZero, transform, color, None, &shape, smooth);
            }
            let mut start = area.origin() + PADDING;
            if self.is_mirrored {
                start.x = area.x1 - PADDING.x - f64::from(item.label.width());
            }
            let transform = transform * Affine::translate(start.to_vec2());
            item.label.draw(scene, transform, None);
        }
    }

    /// Describes it to assistive tools, after its items.
    pub fn describe(&self) -> Vec<(NodeId, Node)> {
        let items = self.items.iter().enumerate().map(|(index, item)| {
            let mut node = Node::new(Role::MenuItem);
            node.set_label(item.name);
            node.set_bounds(to_rect(self.item_area(index)));
            if item.is_enabled {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            } else {
                node.set_disabled();
            }
            (item_id(index), node)
        });
        let mut nodes: Vec<_> = items.collect();
        let mut menu = Node::new(Role::Menu);
        menu.set_bounds(to_rect(self.area));
        menu.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        nodes.push((self.id(), menu));
        nodes
    }

    /// Its own node.
    pub fn id(&self) -> NodeId {
        NodeId(MENU)
    }

    /// The node that has the keyboard.
    pub fn described_focus(&self) -> NodeId {
        self.highlighted.map_or(self.id(), item_id)
    }

    /// Does what an assistive tool wants from a node, if that's in here.
    pub fn perform(&mut self, action: Action, node: NodeId) -> Pressed {
        let index = (0..self.items.len()).find(|index| item_id(*index) == node);
        let Some(index) = index.filter(|index| self.items[*index].is_enabled) else {
            return Pressed::Nothing;
        };
        match action {
            Action::Click => return Pressed::Pick(self.items[index].edit.clone()),
            Action::Focus => self.highlighted = Some(index),
            _ => {}
        }
        Pressed::Nothing
    }
}

fn item_id(index: usize) -> NodeId {
    NodeId(MENU + 1 + index as u64)
}

fn to_rect(rect: Rect) -> accesskit::Rect {
    accesskit::Rect::new(rect.x0, rect.y0, rect.x1, rect.y1)
}

/// Where a menu starts in one direction: at the point, or else it ends there, or else it's
/// as close as the window allows.
fn place(at: f64, length: f64, window: f64) -> f64 {
    if at + length <= window {
        at
    } else if at >= length {
        at - length
    } else {
        (window - length).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_space_in_the_window() {
        assert_eq!(place(10.0, 50.0, 100.0), 10.0);
        assert_eq!(place(80.0, 50.0, 100.0), 30.0);
        assert_eq!(place(40.0, 70.0, 100.0), 30.0);
        assert_eq!(place(40.0, 120.0, 100.0), 0.0);
    }
}
