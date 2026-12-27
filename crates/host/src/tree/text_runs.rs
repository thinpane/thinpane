//! What assistive tools need to read text by letter, word and line, and to edit it.

use accesskit::{Action, Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection};
use kurbo::Vec2;
use text::{Editor, Span, SpanPosition};

use super::{
    View, ViewTree,
    accessibility::{Description, to_id},
    selection::Selection,
};

/// Tags have 31 bits, and what comes before is which part of the view's text it is.
const TAG_BITS: u32 = 32;

/// The view that a node belongs to, and which part of its text it is if it's one.
pub(super) fn from_id(id: NodeId) -> Option<(i32, Option<usize>)> {
    let tag = i32::try_from(id.0 & u64::from(u32::MAX)).ok()?;
    let part = usize::try_from(id.0 >> TAG_BITS).ok()?;
    Some((tag, part.checked_sub(1)))
}

fn run_id(tag: i32, index: usize) -> NodeId {
    NodeId(((index as u64 + 1) << TAG_BITS) | to_id(tag).0)
}

fn to_position(tag: i32, position: SpanPosition) -> TextPosition {
    TextPosition {
        node: run_id(tag, position.span),
        character_index: position.character,
    }
}

fn from_position(tag: i32, position: &TextPosition) -> Option<SpanPosition> {
    let (view, part) = from_id(position.node)?;
    Some(SpanPosition {
        span: part.filter(|_| view == tag)?,
        character: position.character_index,
    })
}

impl View {
    /// The parts of its text, and where that starts in the view.
    fn spans(&self) -> Option<(Vec<Span>, Vec2)> {
        if let Some(field) = &self.input {
            return Some((field.editor().layout().spans(), field.text_offset()));
        }
        let text = self.text.as_ref()?;
        Some((text.layout.spans(), text.origin))
    }

    pub(super) fn span_area(&self, index: usize) -> Option<kurbo::Rect> {
        let (spans, offset) = self.spans()?;
        Some(spans.get(index)?.area + offset)
    }
}

impl ViewTree {
    /// Describes the parts of a view's text, and what's selected in it.
    pub(super) fn describe_text(
        &self,
        tag: i32,
        node: &mut Node,
        description: &mut Description,
    ) -> Vec<NodeId> {
        let view = &self.views[&tag];
        let Some((spans, offset)) = view.spans() else {
            return Vec::new();
        };
        let (text, editor) = if let Some(field) = &view.input {
            (field.editor().layout().text(), Some(field.editor()))
        } else if let Some(text) = &view.text {
            (text.layout.text(), self.selection_in(tag))
        } else {
            return Vec::new();
        };
        let is_on_line = |index: usize, line| {
            let span = spans.get(index);
            span.is_some_and(|span| span.line == line)
        };
        for (index, span) in spans.iter().enumerate() {
            let mut run = describe_span(span, text, offset);
            if index > 0 && is_on_line(index - 1, span.line) {
                run.set_previous_on_line(run_id(tag, index - 1));
            }
            if is_on_line(index + 1, span.line) {
                run.set_next_on_line(run_id(tag, index + 1));
            }
            description.nodes.push((run_id(tag, index), run));
        }
        let selected = editor.and_then(|editor| editor.selection_in(&spans));
        if let Some((anchor, focus)) = selected {
            node.set_text_selection(TextSelection {
                anchor: to_position(tag, anchor),
                focus: to_position(tag, focus),
            });
        }
        if view.input.is_some() || view.text.as_ref().is_some_and(|text| text.can_select()) {
            node.add_action(Action::SetTextSelection);
        }
        (0..spans.len()).map(|index| run_id(tag, index)).collect()
    }

    /// Moves the cursor of a `TextInput`, or selects in it or in a `Text` that allows it.
    pub(super) fn select_described(&mut self, tag: i32, wanted: &TextSelection) {
        let anchor = from_position(tag, &wanted.anchor);
        let focus = from_position(tag, &wanted.focus);
        let (Some(anchor), Some(focus)) = (anchor, focus) else {
            return;
        };
        let select = |editor: &mut Editor| {
            let spans = editor.layout().spans();
            editor.select_in(&spans, anchor, focus)
        };
        if let Some(field) = self.field_mut(tag) {
            field.select_with(select);
            self.show_field_cursor(tag);
            return;
        }
        let text = self.views.get(&tag).and_then(|view| view.text.as_ref());
        if let Some(text) = text.filter(|text| text.can_select()) {
            let mut selection = Selection::new(tag, text);
            if select(&mut selection.editor) {
                self.selection = Some(selection);
                self.show_selection();
            }
        }
    }

    /// Changes all the text of a `TextInput`, as if the user did.
    pub(super) fn replace_field_text(&mut self, tag: i32, text: &str) {
        if let Some(field) = self.field_mut(tag) {
            field.replace(text);
            self.show_field_cursor(tag);
        }
    }
}

fn describe_span(span: &Span, text: &str, offset: Vec2) -> Node {
    let mut node = Node::new(Role::TextRun);
    let area = span.area + offset;
    node.set_bounds(Rect::new(area.x0, area.y0, area.x1, area.y1));
    node.set_text_direction(if span.is_rtl {
        TextDirection::RightToLeft
    } else {
        TextDirection::LeftToRight
    });
    node.set_value(&text[span.range.clone()]);
    let characters = || span.characters.iter();
    let lengths: Vec<_> = characters().map(|character| character.length).collect();
    let positions: Vec<_> = characters().map(|character| character.position).collect();
    let widths: Vec<_> = characters().map(|character| character.width).collect();
    let words = (0..=u8::MAX).zip(characters());
    let words = words.filter(|(_, character)| character.starts_word);
    let words: Vec<_> = words.map(|(index, _)| index).collect();
    node.set_character_lengths(lengths);
    node.set_character_positions(positions);
    node.set_character_widths(widths);
    node.set_word_starts(words);
    node
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use accesskit::{ActionData, ActionRequest, TreeId};
    use kurbo::Size;
    use runtime::{Accessibility, MountOperation, ROOT_TAG};
    use text::{Bounds, Paragraph, Run, Style, TextContext};

    use super::super::{
        Text,
        tests::{insert, view},
    };
    use super::*;

    const TAG: i32 = 4;

    fn set_text(tree: &mut ViewTree, tag: i32, text: &str) {
        let bounds = Bounds {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
            scale: 1.0,
        };
        let runs = [Run::text(text, Style::default())];
        let layout = TextContext::default().layout(&runs, Paragraph::default(), bounds);
        tree.views.get_mut(&tag).unwrap().text = Some(Text {
            origin: Vec2::new(5.0, 6.0),
            layout: Arc::new(layout),
            selectable: true,
            selection_color: 0,
        });
    }

    fn with_text(text: &str) -> ViewTree {
        let mut tree = ViewTree::new(ROOT_TAG);
        insert(&mut tree, TAG, ROOT_TAG, 0, view(0.0, 0.0, 100.0, 50.0));
        set_text(&mut tree, TAG, text);
        tree
    }

    fn describe(tree: &ViewTree) -> Vec<(NodeId, Node)> {
        tree.describe("Test", Size::new(200.0, 100.0), 1.0)
    }

    /// The runs with their texts.
    fn runs(tree: &ViewTree) -> Vec<(NodeId, String)> {
        let nodes = describe(tree).into_iter();
        let runs = nodes.filter(|(_, node)| node.role() == Role::TextRun);
        runs.map(|(id, node)| (id, node.value().unwrap().to_owned()))
            .collect()
    }

    fn perform(tree: &mut ViewTree, action: Action, data: ActionData) {
        let request = ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: to_id(TAG),
            data: Some(data),
        };
        assert_eq!(tree.perform(&request), None);
    }

    #[test]
    fn describes_lines() {
        let tree = with_text("one\ntwo");
        let (first, second) = (run_id(TAG, 0), run_id(TAG, 1));
        let expected = [(first, "one\n".to_owned()), (second, "two".to_owned())];
        assert_eq!(runs(&tree), expected);
        assert_eq!(from_id(second), Some((TAG, Some(1))));
        assert_eq!(from_id(to_id(TAG)), Some((TAG, None)));
        let nodes = describe(&tree);
        let node = |id| &nodes.iter().find(|(other, _)| *other == id).unwrap().1;
        assert_eq!(node(to_id(TAG)).children(), [first, second]);
        assert_eq!(node(first).next_on_line(), None);
        let bounds = node(first).bounds().unwrap();
        assert_eq!((bounds.x0, bounds.y0), (5.0, 6.0));
    }

    #[test]
    fn leaves_out_letters_that_are_not_read() {
        let mut tree = with_text("one");
        let mut tell = |told| {
            tree.apply(vec![MountOperation::SetAccessibility {
                tag: TAG,
                accessibility: Some(Box::new(told)),
            }]);
            runs(&tree).len()
        };
        assert_eq!(tell(Accessibility::default()), 1);
        assert_eq!(
            tell(Accessibility {
                label: "Something else".to_owned(),
                ..Default::default()
            }),
            0
        );
        assert_eq!(
            tell(Accessibility {
                role: "button".to_owned(),
                ..Default::default()
            }),
            0
        );

        // What's inside would be read twice.
        let mut tree = with_text("one");
        let mut inside = view(0.0, 0.0, 10.0, 10.0);
        inside.focusable = true;
        insert(&mut tree, 6, TAG, 0, inside);
        set_text(&mut tree, 6, "two");
        assert_eq!(runs(&tree), [(run_id(6, 0), "two".to_owned())]);
    }

    #[test]
    fn ignores_what_is_not_there_any_more() {
        let mut tree = with_text("one");
        let select = |tree: &mut ViewTree, tag, index, character| {
            let position = |character_index| TextPosition {
                node: run_id(tag, index),
                character_index,
            };
            let selection = TextSelection {
                anchor: position(0),
                focus: position(character),
            };
            let data = ActionData::SetTextSelection(selection);
            perform(tree, Action::SetTextSelection, data);
            tree.selected_text()
        };
        assert_eq!(select(&mut tree, TAG, 1, 1), None);
        assert_eq!(select(&mut tree, 6, 0, 1), None);
        assert_eq!(select(&mut tree, TAG, 0, 9), None);
        assert_eq!(select(&mut tree, TAG, 0, 2).unwrap(), "on");
        // Only fields can be changed.
        perform(&mut tree, Action::SetValue, ActionData::Value("two".into()));
        assert_eq!(runs(&tree)[0].1, "one");
    }
}
