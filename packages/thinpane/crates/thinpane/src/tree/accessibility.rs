//! What assistive tools, like screen readers, are told about the views.

use std::collections::HashSet;

use accesskit::{
    Action, ActionData, ActionRequest, CustomAction, Live, Node, NodeId, Rect, Role, Toggled,
};
use kurbo::{Affine, Size, Vec2};
use thinpane_native::Input;
use thinpane_runtime::{Accessibility, LiveRegion, OptionalNumber, ROOT_TAG, TextLink, Toggle};

use super::{View, ViewTree, placement, size, text_runs::from_id};

/// What assistive tools call a window. It's the same for each, as they have trees of their
/// own.
pub const ROOT: NodeId = NodeId(ROOT_TAG as u64);

/// Between the texts that are read as one, for a short break.
const SEPARATOR: &str = ", ";

/// What an assistive tool wants from the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Of a view, or a link in a text.
    Press(i32),
    /// By its name in the view's [`Accessibility::actions`].
    Action(i32, String),
}

#[derive(Default)]
pub(super) struct Description {
    pub(super) nodes: Vec<(NodeId, Node)>,
    /// What's left out because it's cut off.
    out_of_view: HashSet<i32>,
}

impl ViewTree {
    /// Describes the window and all its views. `area` is the window's, from where the app
    /// starts in it and in logical pixels.
    pub fn describe(&self, title: &str, area: kurbo::Rect, scale: f64) -> Vec<(NodeId, Node)> {
        let mut description = Description::default();
        let mut window = Node::new(Role::Window);
        window.set_label(title);
        window.set_bounds(Rect::new(area.x0, area.y0, area.x1, area.y1));
        let to_window = Affine::scale(scale) * Affine::translate(-area.origin().to_vec2());
        window.set_transform(accesskit::Affine::new(to_window.as_coeffs()));
        let children = match self.front_modal() {
            Some(modal) => self
                .describe_with_children(modal, Vec2::ZERO, false, &mut description)
                .into_iter()
                .collect(),
            None => self.describe_children(&self.views[&self.root], false, &mut description),
        };
        window.set_children(children);
        description.nodes.push((ROOT, window));
        description.nodes
    }

    /// The node with the focus, if assistive tools are told about it.
    pub fn described_focus(&self) -> Option<NodeId> {
        let focused = self.focus.pointed.or(self.focused())?;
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

    /// Does what an assistive tool wants, unless only the app can.
    pub fn perform(&mut self, request: &ActionRequest) -> Option<Request> {
        let (tag, part) = from_id(request.target_node)?;
        let (view, link) = if self.views.contains_key(&tag) {
            (tag, None)
        } else {
            let (text, area) = self.find_link(tag)?;
            (text, Some(area))
        };
        // They can be late.
        if tag == ROOT_TAG || !self.is_shown(view) {
            return None;
        }
        if request.action == Action::ScrollIntoView {
            let (_, data) = self.mounted(view);
            let part = part.and_then(|part| self.views[&view].span_area(part));
            let area = link.or(part).unwrap_or(size(data).to_rect());
            self.scroll_into_view(view, area);
            return None;
        }
        let told = self.views[&view].told();
        if told.is_some_and(|told| told.is_disabled) {
            return None;
        }
        if link.is_some() {
            return (request.action == Action::Click).then_some(Request::Press(tag));
        }
        if request.action == Action::Focus {
            self.focus(tag);
            return None;
        }
        let is_read_only = told.is_some_and(|told| told.is_read_only);
        match (request.action, &request.data) {
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                self.select_described(tag, selection);
                return None;
            }
            (Action::SetValue, Some(ActionData::Value(text))) => {
                if !is_read_only {
                    self.replace_field_text(tag, text);
                }
                return None;
            }
            _ => {}
        }
        let told = told?;
        if request.action == Action::Click {
            return told.is_pressable.then_some(Request::Press(tag));
        }
        let index = match (request.action, &request.data) {
            (Action::CustomAction, Some(ActionData::CustomAction(id))) => {
                usize::try_from(*id).ok()?
            }
            // React Native has nothing to choose a value with, only steps towards it.
            (Action::SetValue, Some(ActionData::NumericValue(value))) => {
                let now = to_number(told.value)?;
                let step = if *value > now {
                    Action::Increment
                } else if *value < now {
                    Action::Decrement
                } else {
                    return None;
                };
                position(told, step)?
            }
            (action, _) => position(told, action)?,
        };
        let action = told.actions.get(index)?;
        Some(Request::Action(tag, action.name.clone()))
    }

    /// The text that a link is in, and where in it.
    fn find_link(&self, tag: i32) -> Option<(i32, kurbo::Rect)> {
        self.views.iter().find_map(|(text, view)| {
            let link = view.links.iter().find(|link| link.tag == tag)?;
            Some((*text, view.link_area(link)?))
        })
    }

    /// The view that assistive tools take for one, if any: itself, or the element it
    /// belongs to.
    pub(super) fn told_around(&self, tag: i32) -> Option<i32> {
        let mut next = Some(tag);
        while let Some(around) = next
            && around != self.root
        {
            let view = self.views.get(&around)?;
            // Nothing in it is content of what's around it then.
            if is_read_as_one(view) {
                return Some(around);
            }
            view.data.as_ref()?;
            next = view.parent.filter(|_| self.is_content(around));
        }
        (tag != self.root && !self.is_skipped(tag, false)).then_some(tag)
    }

    /// Those that assistive tools are told about.
    fn told_children(&self, parent: &View) -> impl Iterator<Item = i32> {
        let is_told = |tag: &i32| {
            let (view, data) = self.mounted(*tag);
            !data.hidden && data.opacity > 0.0 && !view.told().is_some_and(|told| told.is_hidden)
        };
        // The last one is in front.
        let modal = parent
            .children
            .iter()
            .copied()
            .filter(is_told)
            .rfind(|tag| {
                let told = self.views[tag].told();
                told.is_some_and(|told| told.is_modal)
            });
        let mut children = self.read_children(parent);
        children.retain(|tag| is_told(tag) && modal.is_none_or(|modal| modal == *tag));
        children.into_iter()
    }

    /// `in_element` is whether a view around them is read together with the text in it.
    fn describe_children(
        &self,
        parent: &View,
        in_element: bool,
        description: &mut Description,
    ) -> Vec<NodeId> {
        self.told_children(parent)
            .filter_map(|tag| {
                self.describe_with_children(tag, parent.scroll, in_element, description)
            })
            .collect()
    }

    /// `scroll` is that of the view it's in.
    fn describe_with_children(
        &self,
        tag: i32,
        scroll: Vec2,
        in_element: bool,
        description: &mut Description,
    ) -> Option<NodeId> {
        if description.out_of_view.contains(&tag) {
            return None;
        }
        let view = &self.views[&tag];
        let mut node = self.describe_view(tag, in_element);
        let in_element = is_read_as_one(view) || (in_element && self.is_content(tag));
        let (_, data) = self.mounted(tag);
        if data.clips && node.role() != Role::GenericContainer {
            self.leave_out_of_view(view, in_element, &mut description.out_of_view);
        }
        let mut children = describe_links(view, &mut description.nodes);
        let first = description.nodes.len();
        children.extend(self.describe_children(view, in_element, description));
        // AccessKit would take the letters of a text in it for its own.
        let has_letters = description.nodes[first..]
            .iter()
            .any(|(_, node)| node.role() == Role::TextRun);
        if !has_letters && self.has_letters(tag, &node) {
            children.extend(self.describe_text(tag, &mut node, description));
        }
        node.set_children(children);
        node.set_bounds(to_rect(size(data)));
        let to_parent = Affine::translate(-scroll) * placement(data);
        node.set_transform(accesskit::Affine::new(to_parent.as_coeffs()));
        description.nodes.push((to_id(tag), node));
        Some(to_id(tag))
    }

    /// Whether assistive tools can read a view's text by letter. AccessKit lets them only
    /// in some, and what's called differently isn't read as it's written.
    fn has_letters(&self, tag: i32, node: &Node) -> bool {
        let view = &self.views[&tag];
        let has_label = view
            .told()
            .is_some_and(|told| !told.label.is_empty() || !told.labelled_by.is_empty());
        let is_skipped = node.role() == Role::GenericContainer;
        !is_skipped
            && (view.input.is_some()
                || node.role() == Role::Terminal
                || (node.role() == Role::Label && !has_label))
    }

    /// Leaves out what a view cuts off, but not what's next to the rest, to scroll to it.
    /// AccessKit can do the same, but then what is scrolled into view can't be used.
    fn leave_out_of_view(&self, view: &View, in_element: bool, out_of_view: &mut HashSet<i32>) {
        let Some(data) = &view.data else {
            return;
        };
        let mut items = Vec::new();
        self.collect_items(view, in_element, Affine::IDENTITY, &mut items);
        let shown = size(data).to_rect();
        let is_shown: Vec<_> = items
            .iter()
            .map(|(_, area)| area.intersect(shown).area() > 0.0)
            .collect();
        let focused = self.focus.pointed.or(self.focused());
        for (index, (tag, _)) in items.iter().enumerate() {
            let nearby = index.saturating_sub(1)..(index + 2).min(items.len());
            // The focus has to be on something they're told about.
            if !is_shown[nearby].contains(&true)
                && !focused.is_some_and(|focused| self.is_in(focused, *tag))
            {
                out_of_view.insert(*tag);
            }
        }
    }

    /// Finds what assistive tools take for a view's children, and where in it they are.
    fn collect_items(
        &self,
        parent: &View,
        in_element: bool,
        to_view: Affine,
        items: &mut Vec<(i32, kurbo::Rect)>,
    ) {
        let to_view = to_view * Affine::translate(-parent.scroll);
        for tag in self.told_children(parent) {
            let (view, data) = self.mounted(tag);
            let to_view = to_view * placement(data);
            if self.is_skipped(tag, in_element) {
                self.collect_items(view, in_element, to_view, items);
            } else {
                items.push((tag, to_view.transform_rect_bbox(size(data).to_rect())));
            }
        }
    }

    fn is_in(&self, tag: i32, around: i32) -> bool {
        let mut next = Some(tag);
        while let Some(tag) = next {
            if tag == around {
                return true;
            }
            next = self.views.get(&tag).and_then(|view| view.parent);
        }
        false
    }

    /// Whether assistive tools aren't told about a view, but about what's in it.
    fn is_skipped(&self, tag: i32, in_element: bool) -> bool {
        let view = &self.views[&tag];
        view.told().is_some_and(|told| told.is_ignored)
            || (in_element && self.is_content(tag))
            || role(view) == Role::GenericContainer
    }

    /// Without its children and place.
    fn describe_view(&self, tag: i32, in_element: bool) -> Node {
        let view = &self.views[&tag];
        let none = Accessibility::default();
        let told = view.told().unwrap_or(&none);
        let is_skipped = self.is_skipped(tag, in_element);
        let role = role(view);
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
        if is_skipped {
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
            } else if !told.is_disabled {
                node.add_action(Action::SetValue);
            }
            if !field.placeholder().is_empty() {
                node.set_placeholder(field.placeholder());
            }
            if !field.is_secret() {
                node.set_value(field.text());
            }
        }
        node.add_action(Action::ScrollIntoView);
        if !told.is_disabled {
            self.offer_actions(tag, told, &mut node);
        }
        node
    }

    fn offer_actions(&self, tag: i32, told: &Accessibility, node: &mut Node) {
        let (_, data) = self.mounted(tag);
        if data.focusable {
            node.add_action(Action::Focus);
        }
        if told.is_pressable {
            node.add_action(Action::Click);
        }
        for (id, action) in (0..).zip(&told.actions) {
            if let Some(action) = to_action(&action.name) {
                node.add_action(action);
                continue;
            }
            node.add_action(Action::CustomAction);
            let description = if action.label.is_empty() {
                &action.name
            } else {
                &action.label
            };
            node.push_custom_action(CustomAction {
                id,
                description: description.clone(),
            });
        }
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

    /// None if it was cut off.
    fn link_area(&self, link: &TextLink) -> Option<kurbo::Rect> {
        let text = self.text.as_ref()?;
        Some(text.layout.runs_area(&link.runs)? + text.origin)
    }
}

/// Text in other text isn't a view, but what can be pressed is found on its own.
fn describe_links(view: &View, nodes: &mut Vec<(NodeId, Node)>) -> Vec<NodeId> {
    let links = view.links.iter().filter_map(|link| {
        let area = view.link_area(link)?;
        let mut node = Node::new(to_role(&link.role).unwrap_or(Role::Link));
        node.set_label(link.text.trim());
        node.set_bounds(Rect::new(area.x0, area.y0, area.x1, area.y1));
        node.add_action(Action::Click);
        node.add_action(Action::ScrollIntoView);
        nodes.push((to_id(link.tag), node));
        Some(to_id(link.tag))
    });
    links.collect()
}

/// Which of a view's actions it is.
fn position(told: &Accessibility, action: Action) -> Option<usize> {
    let mut actions = told.actions.iter();
    actions.position(|told| to_action(&told.name) == Some(action))
}

/// Those that assistive tools know. The others are described to the user.
fn to_action(name: &str) -> Option<Action> {
    Some(match name {
        "increment" => Action::Increment,
        "decrement" => Action::Decrement,
        "expand" => Action::Expand,
        "collapse" => Action::Collapse,
        _ => return None,
    })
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
    if view.app_input().and_then(Input::text).is_some() {
        return Role::Terminal;
    }
    if let Some(chosen) = chosen {
        return chosen;
    }
    let is_described = told.is_some_and(|told| {
        told.is_element || !told.label.is_empty() || !told.labelled_by.is_empty()
    });
    if told.is_some_and(|told| told.is_modal) {
        Role::Dialog
    } else if view.text.is_some() {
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

pub(super) fn to_id(tag: i32) -> NodeId {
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
    use accesskit::TreeId;
    use thinpane_runtime::{AccessibilityAction, MountOperation};

    use super::super::tests::{family, insert, view};
    use super::*;

    fn tell(tree: &mut ViewTree, tag: i32, told: Accessibility) {
        tree.apply(vec![MountOperation::SetAccessibility {
            tag,
            accessibility: Some(Box::new(told)),
        }]);
    }

    fn describe(tree: &ViewTree, tag: i32) -> Option<Node> {
        let nodes = tree.describe("Test", Size::new(200.0, 100.0).to_rect(), 2.0);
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

    /// AccessKit doesn't offer these to screen readers on Linux.
    #[test]
    fn offers_what_only_other_systems_have() {
        let mut tree = family();
        let action = |name: &str, label: &str| AccessibilityAction {
            name: name.to_owned(),
            label: label.to_owned(),
        };
        let mut told = Accessibility {
            role: "listitem".to_owned(),
            actions: vec![
                action("expand", ""),
                action("archive", "Move to the archive"),
                action("mute", ""),
            ],
            ..Default::default()
        };
        tell(&mut tree, 4, told.clone());
        let node = describe(&tree, 4).unwrap();
        assert!(node.supports_action(Action::Expand));
        assert!(!node.supports_action(Action::Click));
        let actions = node.custom_actions().iter();
        let actions: Vec<_> = actions
            .map(|action| (action.id, action.description.as_str()))
            .collect();
        assert_eq!(actions, [(1, "Move to the archive"), (2, "mute")]);

        let perform = |tree: &mut ViewTree, action, data| {
            tree.perform(&ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: to_id(4),
                data,
            })
        };
        let custom = |id| Some(ActionData::CustomAction(id));
        let named = |name: &str| Some(Request::Action(4, name.to_owned()));
        assert_eq!(perform(&mut tree, Action::Expand, None), named("expand"));
        assert_eq!(perform(&mut tree, Action::Collapse, None), None);
        assert_eq!(
            perform(&mut tree, Action::CustomAction, custom(2)),
            named("mute")
        );
        assert_eq!(perform(&mut tree, Action::CustomAction, custom(3)), None);
        assert_eq!(perform(&mut tree, Action::Click, None), None);

        told.is_disabled = true;
        tell(&mut tree, 4, told);
        let node = describe(&tree, 4).unwrap();
        assert!(!node.supports_action(Action::Expand));
        assert_eq!(perform(&mut tree, Action::Expand, None), None);
    }

    #[test]
    fn points_only_assistive_tools_to_what_they_know() {
        let mut tree = family();
        let point_to = |tree: &mut ViewTree, tag| {
            tree.apply(vec![MountOperation::PointTo { tag }]);
            tree.described_focus()
        };
        let mut content = view(0.0, 0.0, 10.0, 10.0);
        content.scrolling.enabled = false;
        insert(&mut tree, 10, 2, 0, content);
        let button = Accessibility {
            role: "button".to_owned(),
            ..Default::default()
        };
        tell(&mut tree, 2, button);
        // Without any, nothing happens.
        assert_eq!(point_to(&mut tree, 2), None);
        tree.set_assisted(true);
        // What's in the button is read with it.
        assert_eq!(point_to(&mut tree, 10), Some(to_id(2)));
        assert_eq!(tree.focused(), None);

        tell(&mut tree, 2, Accessibility::default());
        tree.focus_pressed(None);
        assert_eq!(point_to(&mut tree, 10), None);
    }

    #[test]
    fn leaves_out_what_is_cut_off() {
        let mut tree = ViewTree::new(ROOT_TAG);
        let mut list = view(0.0, 0.0, 50.0, 20.0);
        list.clips = true;
        list.scrolling.range.y = 60.0;
        insert(&mut tree, 2, ROOT_TAG, 0, list);
        // Around the items, like in a `ScrollView`.
        let mut content = view(0.0, 0.0, 50.0, 80.0);
        content.scrolling.enabled = false;
        insert(&mut tree, 4, 2, 0, content);
        let items = [10, 12, 14, 16];
        for (index, tag) in items.into_iter().enumerate() {
            let mut item = view(0.0, index as f32 * 20.0, 50.0, 20.0);
            item.focusable = true;
            insert(&mut tree, tag, 4, index, item);
        }
        let told = |tree: &ViewTree| items.map(|tag| describe(tree, tag).is_some());
        assert_eq!(told(&tree), [true, true, false, false]);
        tree.scroll_to(2, kurbo::Vec2::new(0.0, 60.0));
        assert_eq!(told(&tree), [false, false, true, true]);

        // The focus stays, wherever it is.
        tree.apply(vec![MountOperation::Focus { tag: 10 }]);
        tree.scroll_to(2, kurbo::Vec2::new(0.0, 60.0));
        assert_eq!(tree.described_focus(), Some(to_id(10)));
        assert_eq!(told(&tree), [true, false, true, true]);
    }
}
