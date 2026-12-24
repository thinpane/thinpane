//! What assistive tools, like screen readers, are told about the views.

use accesskit::{Live, Node, NodeId, Rect, Role, Toggled};
use kurbo::{Affine, Size};
use runtime::{Accessibility, LiveRegion, OptionalNumber, ROOT_TAG, Toggle};

use super::{View, ViewTree, placement, size};

/// What assistive tools call the window.
pub const ROOT: NodeId = NodeId(ROOT_TAG as u64);

/// Between the texts that are read as one, for a short break.
const SEPARATOR: &str = ", ";

impl ViewTree {
    /// Describes the window and all its views. `size` is the window's in logical pixels.
    pub fn describe(&self, title: &str, size: Size, scale: f64) -> Vec<(NodeId, Node)> {
        let mut nodes = Vec::with_capacity(self.views.len());
        let mut window = Node::new(Role::Window);
        window.set_label(title);
        window.set_bounds(to_rect(size));
        window.set_transform(accesskit::Affine::scale(scale));
        let children = self.describe_children(&self.views[&ROOT_TAG], false, &mut nodes);
        window.set_children(children);
        nodes.push((ROOT, window));
        nodes
    }

    /// The node with the focus, if assistive tools are told about it.
    pub fn described_focus(&self) -> Option<NodeId> {
        let focused = self.focused()?;
        let mut next = Some(focused);
        while let Some(tag) = next {
            let view = self.views.get(&tag)?;
            let is_left_out = view.parent.is_some_and(|parent| {
                let mut told = self.told_children(&self.views[&parent]);
                !told.any(|child| child == tag)
            });
            if is_left_out {
                return None;
            }
            next = view.parent;
        }
        Some(to_id(focused))
    }

    /// Those that assistive tools are told about.
    fn told_children<'a>(&'a self, parent: &'a View) -> impl Iterator<Item = i32> + 'a {
        let children = parent.children.iter().copied();
        let is_told = |tag: &i32| {
            let (view, data) = self.mounted(*tag);
            !data.hidden && data.opacity > 0.0 && !view.told().is_some_and(|told| told.is_hidden)
        };
        // The last one is in front.
        let modal = children.clone().filter(is_told).rfind(|tag| {
            let told = self.views[tag].told();
            told.is_some_and(|told| told.is_modal)
        });
        children
            .filter(is_told)
            .filter(move |tag| modal.is_none_or(|modal| modal == *tag))
    }

    /// `in_element` is whether a view around them is read together with the text in it.
    fn describe_children(
        &self,
        parent: &View,
        in_element: bool,
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> Vec<NodeId> {
        self.told_children(parent)
            .map(|tag| {
                let view = &self.views[&tag];
                let mut node = self.describe_view(tag, in_element);
                let in_element = is_read_as_one(view) || (in_element && self.is_content(tag));
                node.set_children(self.describe_children(view, in_element, nodes));
                let (_, data) = self.mounted(tag);
                node.set_bounds(to_rect(size(data)));
                let to_parent = Affine::translate(-parent.scroll) * placement(data);
                node.set_transform(accesskit::Affine::new(to_parent.as_coeffs()));
                if data.clips {
                    node.set_clips_children();
                }
                nodes.push((to_id(tag), node));
                to_id(tag)
            })
            .collect()
    }

    /// Without its children and place.
    fn describe_view(&self, tag: i32, in_element: bool) -> Node {
        let view = &self.views[&tag];
        let none = Accessibility::default();
        let told = view.told().unwrap_or(&none);
        let role = role(view);
        // These are skipped, but not what's in them.
        let is_skipped = told.is_ignored || (in_element && self.is_content(tag));
        let mut node = Node::new(if is_skipped {
            Role::GenericContainer
        } else {
            role
        });
        match told.live_region {
            LiveRegion::Polite => node.set_live(Live::Polite),
            LiveRegion::Assertive => node.set_live(Live::Assertive),
            _ => {}
        }
        if is_skipped || role == Role::GenericContainer {
            return node;
        }

        if let Some(label) = self.label(tag) {
            if role == Role::Label {
                node.set_value(label);
            } else {
                node.set_label(label);
            }
        }
        if !told.hint.is_empty() {
            node.set_description(told.hint.as_str());
        }
        if told.is_modal {
            node.set_modal();
        }
        if told.is_disabled {
            node.set_disabled();
        }
        if told.is_busy {
            node.set_busy();
        }
        if let Some(is_selected) = to_bool(told.selected) {
            node.set_selected(is_selected);
        }
        if let Some(is_expanded) = to_bool(told.expanded) {
            node.set_expanded(is_expanded);
        }
        match told.checked {
            Toggle::Off => node.set_toggled(Toggled::False),
            Toggle::On => node.set_toggled(Toggled::True),
            Toggle::Mixed => node.set_toggled(Toggled::Mixed),
            _ => {}
        }
        if let Some(value) = to_number(told.value) {
            node.set_numeric_value(value);
        }
        if let Some(value) = to_number(told.min_value) {
            node.set_min_numeric_value(value);
        }
        if let Some(value) = to_number(told.max_value) {
            node.set_max_numeric_value(value);
        }
        if !told.value_text.is_empty() {
            node.set_value(told.value_text.as_str());
        }
        if let Some(field) = &view.input {
            if told.is_read_only {
                node.set_read_only();
            }
            if !field.placeholder().is_empty() {
                node.set_placeholder(field.placeholder());
            }
            if !field.is_secret() {
                node.set_value(field.text());
            }
        }
        node
    }

    /// What a view is called.
    fn label(&self, tag: i32) -> Option<String> {
        let view = &self.views[&tag];
        let mut texts = Vec::new();
        if let Some(told) = view.told() {
            for id in &told.labelled_by {
                let other = self.views.iter().find(|(_, other)| {
                    other.parent.is_some() && other.told().is_some_and(|told| told.id == *id)
                });
                if let Some((other, _)) = other {
                    self.collect_text(*other, &mut texts);
                }
            }
        }
        if texts.is_empty() {
            let has_label = view.told().is_some_and(|told| !told.label.is_empty());
            if has_label || view.text.is_some() || is_read_as_one(view) {
                self.collect_text(tag, &mut texts);
            }
        }
        (!texts.is_empty()).then(|| texts.join(SEPARATOR))
    }

    /// A view's own label or text, and that of its content.
    fn collect_text(&self, tag: i32, texts: &mut Vec<String>) {
        let view = &self.views[&tag];
        if let Some(told) = view.told()
            && !told.is_ignored
            && !told.label.is_empty()
        {
            texts.push(told.label.clone());
            return;
        }
        if let Some(text) = &view.text
            && !view.told().is_some_and(|told| told.is_ignored)
        {
            // Without the views in it, which come after.
            let text = text.layout.text().replace('\u{fffc}', "");
            if !text.trim().is_empty() {
                texts.push(text.trim().to_owned());
            }
        }
        for child in self.told_children(view) {
            if self.is_content(child) {
                self.collect_text(child, texts);
            }
        }
    }

    /// Whether a view belongs to an element around it, because nothing can be done with it
    /// on its own.
    fn is_content(&self, tag: i32) -> bool {
        let (view, data) = self.mounted(tag);
        let is_element = view.told().is_some_and(|told| told.is_element);
        !data.focusable
            // Images with a description always are.
            && (!is_element || view.image.is_some())
            && matches!(
                role(view),
                Role::GenericContainer | Role::Group | Role::Heading | Role::Image | Role::Label
            )
    }
}

impl View {
    fn told(&self) -> Option<&Accessibility> {
        self.accessibility.as_deref()
    }
}

/// Whether assistive tools read all the text in it at once.
fn is_read_as_one(view: &View) -> bool {
    view.told().is_some_and(|told| told.is_element)
        || matches!(
            role(view),
            Role::Button
                | Role::CheckBox
                | Role::Link
                | Role::ListBoxOption
                | Role::MenuItem
                | Role::RadioButton
                | Role::Switch
                | Role::Tab
        )
}

fn role(view: &View) -> Role {
    let told = view.told();
    let chosen = told.and_then(|told| to_role(&told.role));
    if let Some(field) = &view.input {
        return if field.is_secret() {
            Role::PasswordInput
        } else if matches!(chosen, Some(Role::Search | Role::SearchInput)) {
            Role::SearchInput
        } else if chosen == Some(Role::ComboBox) {
            Role::EditableComboBox
        } else if field.is_multiline() {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
    }
    if let Some(chosen) = chosen {
        return chosen;
    }
    let is_described = told.is_some_and(|told| {
        told.is_element || !told.label.is_empty() || !told.labelled_by.is_empty()
    });
    if view.text.is_some() {
        Role::Label
    } else if view.image.is_some() && is_described {
        Role::Image
    } else if view
        .data
        .as_ref()
        .is_some_and(|data| data.scrolling.enabled)
    {
        Role::ScrollView
    } else if is_described {
        Role::Group
    } else {
        // Assistive tools skip it, but not what's in it.
        Role::GenericContainer
    }
}

/// Takes the names of both `role` and `accessibilityRole`.
fn to_role(name: &str) -> Option<Role> {
    Some(match name {
        "adjustable" | "slider" => Role::Slider,
        "alert" => Role::Alert,
        "alertdialog" => Role::AlertDialog,
        "application" => Role::Application,
        "article" => Role::Article,
        "banner" => Role::Banner,
        "button" | "imagebutton" | "togglebutton" => Role::Button,
        "cell" => Role::Cell,
        "checkbox" => Role::CheckBox,
        "columnheader" => Role::ColumnHeader,
        "combobox" | "dropdownlist" => Role::ComboBox,
        "complementary" => Role::Complementary,
        "contentinfo" => Role::ContentInfo,
        "definition" => Role::Definition,
        "dialog" => Role::Dialog,
        "directory" | "list" => Role::List,
        "document" => Role::Document,
        "feed" => Role::Feed,
        "figure" => Role::Figure,
        "form" => Role::Form,
        "grid" => Role::Grid,
        "group" | "summary" => Role::Group,
        "header" | "heading" => Role::Heading,
        "image" | "img" => Role::Image,
        "link" => Role::Link,
        "listitem" => Role::ListItem,
        "log" => Role::Log,
        "main" => Role::Main,
        "marquee" => Role::Marquee,
        "math" => Role::Math,
        "menu" => Role::Menu,
        "menubar" => Role::MenuBar,
        "menuitem" => Role::MenuItem,
        "meter" => Role::Meter,
        "navigation" => Role::Navigation,
        "none" | "presentation" => Role::GenericContainer,
        "note" => Role::Note,
        "option" => Role::ListBoxOption,
        "progressbar" => Role::ProgressIndicator,
        "radio" => Role::RadioButton,
        "radiogroup" => Role::RadioGroup,
        "region" => Role::Region,
        "row" => Role::Row,
        "rowgroup" => Role::RowGroup,
        "rowheader" => Role::RowHeader,
        "scrollbar" => Role::ScrollBar,
        "scrollview" | "horizontalscrollview" => Role::ScrollView,
        "search" => Role::Search,
        "searchbox" => Role::SearchInput,
        "separator" => Role::Splitter,
        "spinbutton" => Role::SpinButton,
        "status" => Role::Status,
        "switch" => Role::Switch,
        "tab" => Role::Tab,
        "tabbar" | "tablist" => Role::TabList,
        "table" => Role::Table,
        "tabpanel" => Role::TabPanel,
        "term" => Role::Term,
        "text" => Role::Label,
        "timer" => Role::Timer,
        "toolbar" => Role::Toolbar,
        "tooltip" => Role::Tooltip,
        "tree" => Role::Tree,
        "treegrid" => Role::TreeGrid,
        "treeitem" => Role::TreeItem,
        // The others are for parts of Android.
        _ => return None,
    })
}

fn to_id(tag: i32) -> NodeId {
    NodeId(u64::try_from(tag).expect("tags aren't negative"))
}

fn to_rect(size: Size) -> Rect {
    Rect::new(0.0, 0.0, size.width, size.height)
}

fn to_bool(toggle: Toggle) -> Option<bool> {
    match toggle {
        Toggle::On => Some(true),
        Toggle::Off => Some(false),
        _ => None,
    }
}

fn to_number(number: OptionalNumber) -> Option<f64> {
    number.is_set.then_some(number.number.into())
}

#[cfg(test)]
mod tests {
    use runtime::MountOperation;

    use super::super::tests::{family, insert, view};
    use super::*;

    fn tell(tree: &mut ViewTree, tag: i32, told: Accessibility) {
        tree.apply(vec![MountOperation::SetAccessibility {
            tag,
            accessibility: Some(Box::new(told)),
        }]);
    }

    fn describe(tree: &ViewTree, tag: i32) -> Option<Node> {
        let nodes = tree.describe("Test", Size::new(200.0, 100.0), 2.0);
        let node = nodes.into_iter().find(|(id, _)| *id == to_id(tag));
        node.map(|(_, node)| node)
    }

    /// AccessKit doesn't pass these on to screen readers on Linux.
    #[test]
    fn describes_what_only_other_systems_have() {
        let mut tree = family();
        let told = Accessibility {
            role: "combobox".to_owned(),
            expanded: Toggle::Off,
            value_text: "Medium".to_owned(),
            ..Default::default()
        };
        tell(&mut tree, 4, told);
        let node = describe(&tree, 4).unwrap();
        assert_eq!(node.role(), Role::ComboBox);
        assert_eq!(node.is_expanded(), Some(false));
        assert_eq!(node.value(), Some("Medium"));
    }

    #[test]
    fn keeps_the_focus_among_what_is_told() {
        let mut tree = family();
        let mut focusable = view(0.0, 0.0, 10.0, 10.0);
        focusable.focusable = true;
        insert(&mut tree, 8, 4, 0, focusable);
        assert_eq!(tree.described_focus(), None);
        tree.apply(vec![MountOperation::Focus { tag: 8 }]);
        assert_eq!(tree.described_focus(), Some(to_id(8)));

        let told = Accessibility {
            is_modal: true,
            ..Default::default()
        };
        tell(&mut tree, 6, told);
        assert!(describe(&tree, 6).is_some());
        assert!(describe(&tree, 8).is_none());
        assert_eq!(tree.described_focus(), None);
    }
}
