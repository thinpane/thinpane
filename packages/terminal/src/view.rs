//! The view that shows a terminal, and what the user does in it.

use std::{ops::Range, sync::Arc};

use serde::Deserialize;
use thinpane_native::{
    Context, Input, Key, KeyUse, Mouse, MouseAction, MouseButton, MouseCursor, Scroll, ShownText,
    TextCursor, Wheel,
    anyrender::Scene,
    kurbo::{Rect, Vec2},
    peniko::Color,
};

use crate::{
    accessibility,
    ghostty::{Button, Colors, Drag, MouseEvent, Rgb, Size},
    paint::{Extras, Font, Look},
    terminal::{MAX_HOLD, State, Terminal},
};

/// How many steps of the wheel are sent at once.
const MAX_STEPS: f64 = 100.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Properties {
    /// Its id.
    pub terminal: u32,
    font_family: String,
    font_size: f64,
    line_height: f64,
    has_links: bool,
    text_color: u32,
    background: u32,
    cursor: Option<u32>,
    cursor_text: Option<u32>,
    selection: u32,
    palette: Vec<u32>,
}

pub struct View {
    /// None if it's closed.
    terminal: Option<Arc<Terminal>>,
    font: Font,
    colors: Colors,
    look: Look,
    has_links: bool,
}

fn to_rgb(color: u32) -> Rgb {
    let [_, r, g, b] = color.to_be_bytes();
    Rgb { r, g, b }
}

fn to_color(color: u32) -> Color {
    let [alpha, red, green, blue] = color.to_be_bytes();
    Color::from_rgba8(red, green, blue, alpha)
}

impl View {
    pub fn new(terminal: Option<Arc<Terminal>>, properties: Properties) -> Self {
        let mut palette = [Rgb::default(); 16];
        for (color, chosen) in palette.iter_mut().zip(&properties.palette) {
            *color = to_rgb(*chosen);
        }
        Self {
            terminal,
            font: Font {
                family: properties.font_family,
                size: properties.font_size.clamp(1.0, 500.0),
                line_height: properties.line_height.clamp(0.5, 5.0),
            },
            colors: Colors {
                text: to_rgb(properties.text_color),
                background: to_rgb(properties.background),
                cursor: properties.cursor.map(to_rgb),
                palette,
            },
            look: Look {
                selection: to_color(properties.selection),
                cursor_text: properties.cursor_text.map(to_color),
            },
            has_links: properties.has_links,
        }
    }

    fn change<T: Default>(&self, then: impl FnOnce(&mut State) -> T) -> T {
        self.terminal
            .as_ref()
            .map(|terminal| terminal.change(then))
            .unwrap_or_default()
    }

    fn redraw(&self) {
        if let Some(terminal) = &self.terminal {
            terminal.redraw();
        }
    }

    /// Sends the program something that the user typed.
    fn type_data(&self, data: Vec<u8>) {
        if data.is_empty() {
            return;
        }
        let looks_different = self.change(|state| {
            let was_scrolled =
                state.ghostty.viewport().offset < state.ghostty.viewport().max_offset;
            let had_selection = state.ghostty.has_selection();
            if had_selection {
                state.ghostty.clear_selection();
            }
            state.scroll_to_end();
            state.cursor_version += 1;
            state.ghostty.send(&data);
            was_scrolled || had_selection
        });
        if looks_different {
            self.redraw();
        }
    }
}

impl thinpane_native::View for View {
    fn draw(&self, context: &Context) -> Scene {
        let Some(terminal) = &self.terminal else {
            return Scene::new();
        };
        if context.size.is_zero_area() {
            return Scene::new();
        }
        terminal.shown_with(context.redraw());
        let mut painter = terminal.shared.painter.lock();
        painter.use_font(&self.font, context);
        let cell = painter.grid.cell;
        let (columns, rows) = painter.fit(context.size, context.scale);
        let size = Size {
            columns,
            rows,
            cell_width: cell.width as u32,
            cell_height: cell.height as u32,
        };

        let screen = &terminal.shared.screen;
        let (mut screen, state) = terminal.change(|state| {
            state.scale = context.scale;
            state.ghostty.set_colors(&self.colors);
            state.fit(size);
            let viewport = state.ghostty.viewport();
            let is_at_end = viewport.offset >= viewport.max_offset;
            if is_at_end {
                state.row_offset = 0.0;
            }
            let held = state.ghostty.held_since();
            if held.is_some_and(|since| since.elapsed() >= MAX_HOLD) {
                state.ghostty.release();
            }
            let mut screen = screen.lock();
            // The program is still changing it. What's further up can be seen anyway.
            if state.ghostty.held_since().is_none() || !is_at_end {
                screen.begin_update(&state.ghostty);
            }
            let drawn = Drawn {
                row_offset: state.row_offset,
                first_row: viewport.offset,
                is_focused: state.is_focused,
                composed: state.composed.clone(),
                link: state.mouse.link.clone().filter(|_| self.has_links),
            };
            (screen, drawn)
        });
        screen.end_update();
        let cursor = screen.cursor();
        let extras = Extras {
            look: self.look,
            row_offset: state.row_offset,
            first_row: state.first_row,
            is_focused: state.is_focused,
            shows_cursor: context.shows_cursor,
            composed: &state.composed,
            link: state.link.as_ref(),
        };
        let scene = painter.draw(&mut screen, context, &extras);
        screen.clean();
        drop(screen);

        if let Some(cursor) = cursor {
            let place = (
                f64::from(cursor.column) * cell.width,
                f64::from(cursor.row) * cell.height,
            );
            terminal.change(|state| {
                if state.cursor != place {
                    state.cursor = place;
                    state.cursor_version += 1;
                }
                state.cursor_blinks = cursor.blinks;
            });
        } else {
            terminal.change(|state| state.cursor_blinks = false);
        }
        scene
    }

    fn input(&self) -> Option<&dyn Input> {
        self.terminal.as_ref().map(|_| self as &dyn Input)
    }
}

/// What's drawn besides the screen.
struct Drawn {
    row_offset: f64,
    first_row: u64,
    is_focused: bool,
    composed: String,
    link: Option<crate::ghostty::Link>,
}

/// Whether links can be opened with these.
fn opens_links(modifiers: thinpane_native::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.meta
    } else {
        modifiers.ctrl
    }
}

fn edit_of(key: &Key) -> Option<KeyUse> {
    let modifiers = key.modifiers;
    let is_edit = if cfg!(target_os = "macos") {
        modifiers.meta && !modifiers.ctrl && !modifiers.alt && !modifiers.shift
    } else {
        modifiers.ctrl && modifiers.shift && !modifiers.alt && !modifiers.meta
    };
    match key.shortcut {
        Some('c') if is_edit => return Some(KeyUse::Copy),
        Some('v') if is_edit => return Some(KeyUse::Paste),
        _ => {}
    }
    match &*key.key {
        "Copy" => Some(KeyUse::Copy),
        "Paste" => Some(KeyUse::Paste),
        _ => None,
    }
}

fn to_button(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Middle => Button::Middle,
        MouseButton::Right => Button::Right,
    }
}

impl Input for View {
    fn set_focused(&self, is_focused: bool) {
        let is_other = self.change(|state| {
            let is_other = state.is_focused != is_focused;
            if is_other {
                state.is_focused = is_focused;
                state.composed.clear();
                state.ghostty.report_focus(is_focused);
            }
            is_other
        });
        if is_other {
            self.redraw();
        }
    }

    fn press_key(&self, key: &Key) -> KeyUse {
        if let Some(edit) = edit_of(key) {
            return edit;
        }
        let data = self.change(|state| state.ghostty.encode_key(key, true));
        // macOS and the app have those.
        if data.is_empty() && cfg!(target_os = "macos") && key.modifiers.meta {
            return KeyUse::None;
        }
        self.type_data(data);
        KeyUse::Used
    }

    fn release_key(&self, key: &Key) {
        if edit_of(key).is_none() {
            self.change(|state| {
                let data = state.ghostty.encode_key(key, false);
                state.ghostty.send(&data);
            });
        }
    }

    fn compose(&self, text: &str, _: Option<Range<usize>>) {
        let is_other = self.change(|state| {
            let is_other = state.composed != text;
            if is_other {
                text.clone_into(&mut state.composed);
                state.scroll_to_end();
            }
            is_other
        });
        if is_other {
            self.redraw();
        }
    }

    fn commit(&self, text: &str) {
        self.type_data(text.as_bytes().to_vec());
    }

    fn cursor(&self) -> Option<TextCursor> {
        self.terminal.as_ref()?.read(|state| {
            let size = state.ghostty.size();
            let (x, y) = state.cursor;
            let area = Rect::new(
                x,
                y,
                x + f64::from(size.cell_width),
                y + f64::from(size.cell_height),
            );
            Some(TextCursor {
                area: area.scale_from_origin(1.0 / state.scale),
                blinks: state.cursor_blinks,
                version: state.cursor_version,
            })
        })
    }

    fn mouse(&self, mouse: &Mouse) -> bool {
        let Some(terminal) = &self.terminal else {
            return false;
        };
        let Mouse {
            action,
            button,
            clicks,
            modifiers,
            ..
        } = *mouse;
        let (x, y, is_on_grid, was_over) = terminal.change(|state| {
            let x = mouse.position.x * state.scale;
            let y = mouse.position.y * state.scale;
            state.mouse.is_wanted = state.ghostty.wants_mouse(modifiers);
            let can_open = self.has_links
                && action != MouseAction::Leave
                && opens_links(modifiers)
                && !state.mouse.selects;
            state.mouse.over = can_open.then_some((x, y));
            let is_on_grid = state.is_on_grid(x, y);
            (x, y + state.row_offset, is_on_grid, state.find_link())
        });
        if was_over {
            terminal.redraw();
        }

        let report = |state: &mut State, button: Option<Button>| {
            let event = MouseEvent {
                action,
                button,
                x,
                y,
                modifiers,
                is_pressed: !state.mouse.reported.is_empty(),
            };
            let data = state.ghostty.encode_mouse(&event);
            state.ghostty.send(&data);
        };
        let here = Drag {
            x,
            y,
            is_block: modifiers.alt,
        };
        let button = button.map(to_button);
        match action {
            MouseAction::Press => {
                let Some(button) = button else {
                    return false;
                };
                let (is_used, selects) = terminal.change(|state| {
                    if button == Button::Left && state.mouse.link.is_some() {
                        state.mouse.pressed_link.clone_from(&state.mouse.link);
                        return (true, false);
                    }
                    if state.mouse.is_wanted {
                        // The program doesn't know of what's next to its screen.
                        if !is_on_grid && state.mouse.reported.is_empty() {
                            return (button == Button::Left, false);
                        }
                        if !state.mouse.reported.contains(&button) {
                            state.mouse.reported.push(button);
                        }
                        report(state, Some(button));
                        return (true, false);
                    }
                    if button == Button::Left {
                        state.mouse.selects = true;
                        state.ghostty.start_selection(x, y, clicks);
                        return (true, true);
                    }
                    (false, false)
                });
                if selects {
                    terminal.redraw();
                }
                is_used
            }
            MouseAction::Move => {
                let selects = terminal.change(|state| {
                    let held = state.mouse.reported.first().copied();
                    let is_hovered = button.is_none() && is_on_grid;
                    if held.is_some() || (is_hovered && state.mouse.is_wanted) {
                        report(state, held);
                    }
                    state.mouse.selects
                });
                if selects {
                    terminal.drag(here);
                }
                true
            }
            MouseAction::Release => {
                let (selects, link) = terminal.change(|state| {
                    let Some(button) = button else {
                        return (false, None);
                    };
                    let reported = &mut state.mouse.reported;
                    if let Some(index) = reported.iter().position(|held| *held == button) {
                        reported.remove(index);
                        report(state, Some(button));
                        return (false, None);
                    }
                    if button != Button::Left {
                        return (false, None);
                    }
                    let pressed = state.mouse.pressed_link.take();
                    let link = pressed.filter(|link| state.mouse.link.as_ref() == Some(link));
                    (std::mem::take(&mut state.mouse.selects), link)
                });
                if selects {
                    terminal.end_drag();
                }
                if let Some(link) = link {
                    terminal.open_link(link);
                }
                true
            }
            MouseAction::Leave => true,
        }
    }

    fn mouse_cursor(&self) -> Option<MouseCursor> {
        self.terminal.as_ref()?.read(|state| {
            let shape = state.ghostty.mouse_shape();
            Some(if state.mouse.link.is_some() {
                MouseCursor::Pointer
            } else if state.mouse.is_wanted && shape == MouseCursor::Text {
                // Nothing is selected then.
                MouseCursor::Default
            } else {
                shape
            })
        })
    }

    fn wheel(&self, wheel: &Wheel) -> bool {
        self.change(|state| {
            let is_wanted = state.ghostty.wants_mouse(wheel.modifiers);
            if !is_wanted && !state.ghostty.scrolls_with_arrows() {
                state.mouse.wheel = (0.0, 0.0);
                return false;
            }
            let size = state.ghostty.size();
            // What's less than a cell is kept for the next time.
            let steps = |rest: &mut f64, delta: f64, cell: u32| {
                if delta.signum() != rest.signum() {
                    *rest = 0.0;
                }
                *rest += delta * state.scale / f64::from(cell.max(1));
                let steps = rest.trunc();
                *rest -= steps;
                steps.clamp(-MAX_STEPS, MAX_STEPS) as i32
            };
            let (mut rest_x, mut rest_y) = state.mouse.wheel;
            let down = steps(&mut rest_y, wheel.delta.y, size.cell_height);
            let right = steps(&mut rest_x, wheel.delta.x, size.cell_width);
            state.mouse.wheel = (rest_x, rest_y);
            let mut data = Vec::new();
            // It scrolls from anywhere in the view, also next to a limited grid.
            if is_wanted {
                let event = |button| MouseEvent {
                    action: MouseAction::Press,
                    button: Some(button),
                    x: wheel.position.x * state.scale,
                    y: wheel.position.y * state.scale,
                    modifiers: wheel.modifiers,
                    is_pressed: true,
                };
                let vertical = if down < 0 {
                    Button::WheelUp
                } else {
                    Button::WheelDown
                };
                let horizontal = if right < 0 {
                    Button::WheelLeft
                } else {
                    Button::WheelRight
                };
                let (vertical, horizontal) = (event(vertical), event(horizontal));
                for _ in 0..down.abs() {
                    data.extend(state.ghostty.encode_mouse(&vertical));
                }
                for _ in 0..right.abs() {
                    data.extend(state.ghostty.encode_mouse(&horizontal));
                }
            } else {
                let name = if down < 0 { "ArrowUp" } else { "ArrowDown" };
                let key = Key {
                    key: name.to_owned(),
                    code: name.to_owned(),
                    ..Key::default()
                };
                for _ in 0..down.abs() {
                    data.extend(state.ghostty.encode_key(&key, true));
                }
            }
            state.ghostty.send(&data);
            true
        })
    }

    fn scroll(&self) -> Option<Scroll> {
        self.terminal.as_ref()?.read(|state| {
            if state.ghostty.is_alternate() {
                return None;
            }
            let viewport = state.ghostty.viewport();
            let cell = f64::from(state.ghostty.size().cell_height);
            let range = viewport.max_offset as f64 * cell;
            let offset = (viewport.offset as f64 * cell + state.row_offset).min(range);
            Some(Scroll {
                offset: Vec2::new(0.0, offset / state.scale),
                range: Vec2::new(0.0, range / state.scale),
            })
        })
    }

    fn scroll_to(&self, offset: Vec2) {
        self.change(|state| {
            let cell = f64::from(state.ghostty.size().cell_height.max(1));
            let offset = (offset.y * state.scale).round().max(0.0);
            let row = (offset / cell).floor();
            state.ghostty.scroll_to(row as u64);
            let viewport = state.ghostty.viewport();
            state.row_offset = if viewport.offset < viewport.max_offset {
                offset - row * cell
            } else {
                0.0
            };
            state.find_link();
        });
    }

    fn selected_text(&self) -> Option<String> {
        Some(self.terminal.as_ref()?.selected_text())
    }

    fn select_all(&self) {
        if let Some(terminal) = &self.terminal {
            terminal.select_all();
        }
    }

    fn paste(&self, text: &str) {
        if let Some(terminal) = &self.terminal {
            terminal.paste(text);
        }
    }

    fn text(&self) -> Option<ShownText> {
        let terminal = self.terminal.as_ref()?;
        let screen = &terminal.shared.screen;
        let (mut screen, place) = terminal.read(|state| {
            let mut screen = screen.lock();
            if state.ghostty.held_since().is_none() {
                screen.begin_update(&state.ghostty);
            }
            let size = state.ghostty.size();
            let place = accessibility::Place {
                cell_width: f64::from(size.cell_width) / state.scale,
                cell_height: f64::from(size.cell_height) / state.scale,
                row_offset: state.row_offset / state.scale,
            };
            (screen, place)
        });
        screen.end_update();
        Some(accessibility::describe(&mut screen, place))
    }
}
