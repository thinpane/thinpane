//! What's in an app's windows, as screen readers are told.

use std::fmt::{self, Display, Formatter};

use zbus::zvariant::OwnedObjectPath;

macro_rules! roles {
    ($($role:ident $name:literal $number:literal,)*) => {
        /// What an element is, by the names that React Native has for most.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Role {
            $($role,)*
            /// Another one, by its number in AT-SPI.
            Other(u32),
        }

        impl Role {
            pub(crate) fn from_number(number: u32) -> Self {
                match number {
                    $($number => Self::$role,)*
                    _ => Self::Other(number),
                }
            }

            /// By what it's printed as.
            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$role),)*
                    _ => name.strip_prefix("role ")?.parse().ok().map(Self::Other),
                }
            }
        }

        impl Display for Role {
            fn fmt(&self, f: &mut Formatter) -> fmt::Result {
                match self {
                    $(Self::$role => f.write_str($name),)*
                    Self::Other(number) => write!(f, "role {number}"),
                }
            }
        }
    };
}

roles! {
    AlertDialog "alert dialog" 2,
    Checkbox "checkbox" 7,
    ColumnHeader "column header" 10,
    ComboBox "combo box" 11,
    Dialog "dialog" 16,
    Window "window" 23,
    Image "image" 27,
    Text "text" 29,
    List "list" 31,
    ListItem "list item" 32,
    Menu "menu" 33,
    MenuBar "menu bar" 34,
    MenuItem "menu item" 35,
    Tab "tab" 37,
    TabList "tab list" 38,
    // Also what scrolls.
    Group "group" 39,
    PasswordField "password field" 40,
    Progress "progress" 42,
    Button "button" 43,
    Radio "radio" 44,
    RowHeader "row header" 47,
    ScrollBar "scrollbar" 48,
    TabPanel "tab panel" 49,
    Separator "separator" 50,
    Slider "slider" 51,
    SpinButton "spin button" 52,
    Status "status" 54,
    Table "table" 55,
    Cell "cell" 56,
    Switch "switch" 62,
    Toolbar "toolbar" 63,
    Tooltip "tooltip" 64,
    Tree "tree" 65,
    TreeGrid "tree grid" 66,
    Application "application" 78,
    Field "field" 79,
    Document "document" 82,
    Heading "heading" 83,
    Form "form" 87,
    Link "link" 88,
    Row "row" 90,
    TreeItem "tree item" 91,
    Note "note" 97,
    Alert "alert" 101,
    Meter "meter" 103,
    Article "article" 109,
    // A part of the window, like its navigation.
    Landmark "landmark" 110,
    Log "log" 111,
    Marquee "marquee" 112,
    Math "math" 113,
    Timer "timer" 115,
    Term "term" 122,
    Definition "definition" 123,
}

impl Role {
    /// The elements with this role and exactly this name.
    pub fn named(self, name: impl Into<String>) -> Query {
        Query::from(self).with_name(name)
    }

    /// The elements with this role and a name that this is a part of.
    pub fn containing(self, part: impl Into<String>) -> Query {
        Query::from(self).with_part(part)
    }
}

macro_rules! states {
    ($($(#[$doc:meta])* $state:ident $name:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum State {
            $($(#[$doc])* $state,)*
        }

        impl State {
            /// By what it's printed as.
            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$state),)*
                    _ => None,
                }
            }
        }

        impl Display for State {
            fn fmt(&self, f: &mut Formatter) -> fmt::Result {
                f.write_str(match self {
                    $(Self::$state => $name,)*
                })
            }
        }
    };
}

states! {
    Busy "busy",
    /// Also a switch that's on.
    Checked "checked",
    Disabled "disabled",
    Focused "focused",
    Modal "modal",
    Multiline "multiline",
    /// Neither checked nor unchecked, or progress that isn't known.
    Mixed "mixed",
    ReadOnly "read-only",
    Selectable "selectable",
    Selected "selected",
}

impl State {
    /// In the order they are in AT-SPI.
    pub(crate) fn all_in(states: &[u32]) -> Vec<Self> {
        const ENABLED: usize = 8;
        const STATES: [(usize, State); 10] = [
            (3, State::Busy),
            (4, State::Checked),
            (12, State::Focused),
            (16, State::Modal),
            (17, State::Multiline),
            // What a switch is instead of checked.
            (20, State::Checked),
            (22, State::Selectable),
            (23, State::Selected),
            (32, State::Mixed),
            (43, State::ReadOnly),
        ];
        let has = |bit: usize| {
            states
                .get(bit / 32)
                .is_some_and(|bits| bits & (1 << (bit % 32)) != 0)
        };
        let found = STATES.into_iter().filter(|(bit, _)| has(*bit));
        let disabled = (!has(ENABLED)).then_some(Self::Disabled);
        found.map(|(_, state)| state).chain(disabled).collect()
    }
}

/// A part of a window, in the same pixels as the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    /// What both have. It has no size if that's nothing.
    pub fn intersect(&self, other: &Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        Self {
            x,
            y,
            width: (right - x).max(0.0),
            height: (bottom - y).max(0.0),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn middle(&self) -> (u32, u32) {
        (
            (self.x + self.width / 2.0) as u32,
            (self.y + self.height / 2.0) as u32,
        )
    }
}

/// Something in a window. It's printed as `button "Send" hint "To everyone" focused`.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub role: Role,
    /// Its label, or else the text in it.
    pub name: String,
    /// What it does, or an empty text.
    pub hint: String,
    pub states: Vec<State>,
    /// Of a slider or progress.
    pub value: Option<f64>,
    /// What was typed into a field.
    pub content: Option<String>,
    /// Where it is in its window. It can be out of view.
    pub area: Area,
    /// Whether it does something when it's pressed.
    pub(crate) is_pressable: bool,
    /// The window that it's in, by how many opened before.
    pub window: u32,
    /// How many others it's in.
    pub depth: usize,
    pub(crate) path: OwnedObjectPath,
}

impl Element {
    pub fn is(&self, state: State) -> bool {
        self.states.contains(&state)
    }
}

impl Display for Element {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "{} {:?}", self.role, self.name)?;
        if !self.hint.is_empty() {
            write!(f, " hint {:?}", self.hint)?;
        }
        for state in &self.states {
            write!(f, " {state}")?;
        }
        if let Some(value) = self.value {
            write!(f, " {value}")?;
        }
        match &self.content {
            Some(content) if !content.is_empty() => write!(f, " with {content:?}"),
            _ => Ok(()),
        }
    }
}

/// All that's in the app's windows. Printed, each has a line, below what it's in.
///
/// Of what scrolls, it only has what's in view and what's next to that. The rest has to be
/// scrolled to, like a user would.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Elements(pub(crate) Vec<Element>);

impl Elements {
    pub fn iter(&self) -> impl Iterator<Item = &Element> {
        self.0.iter()
    }

    /// Those that a query is about, from the top.
    pub fn all(&self, query: impl Into<Query>) -> Vec<&Element> {
        let query = query.into();
        let found = self.iter().filter(|element| query.matches(element));
        match query.index {
            Some(index) => found.skip(index).take(1).collect(),
            None => found.collect(),
        }
    }

    /// The first of those.
    pub fn find(&self, query: impl Into<Query>) -> Option<&Element> {
        self.all(query).first().copied()
    }

    pub fn has(&self, query: impl Into<Query>) -> bool {
        self.find(query).is_some()
    }

    /// Those around an element, from the closest.
    pub(crate) fn around(&self, element: &Element) -> impl Iterator<Item = &Element> {
        let index = self.0.iter().position(|other| other.path == element.path);
        let mut depth = element.depth;
        let before = self.0[..index.unwrap_or(0)].iter().rev();
        before.filter(move |other| {
            let is_around = other.depth < depth;
            depth = depth.min(other.depth);
            is_around
        })
    }
}

impl Display for Elements {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        for element in &self.0 {
            writeln!(f, "{}{element}", "  ".repeat(element.depth))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Name {
    Is(String),
    Contains(String),
}

/// Which element is meant. A name alone is enough if only one element has it:
///
/// ```
/// # use test_compositor::{Query, Role::{Button, Dialog}, State::Focused};
/// # let queries: [Query; 5] = [
/// "Create link".into(),
/// Button.named("Create link"),
/// Button.containing("link").with(Focused),
/// Button.named("Revoke").nth(1), // the second one
/// Dialog.into(),
/// # ];
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    role: Option<Role>,
    name: Option<Name>,
    hint: Option<String>,
    value: Option<f64>,
    content: Option<String>,
    with: Vec<State>,
    without: Vec<State>,
    index: Option<usize>,
}

impl Query {
    pub(crate) fn with_name(self, name: impl Into<String>) -> Self {
        Self {
            name: Some(Name::Is(name.into())),
            ..self
        }
    }

    pub(crate) fn with_part(self, part: impl Into<String>) -> Self {
        Self {
            name: Some(Name::Contains(part.into())),
            ..self
        }
    }

    /// Only those with exactly this hint.
    pub fn with_hint(self, hint: impl Into<String>) -> Self {
        Self {
            hint: Some(hint.into()),
            ..self
        }
    }

    /// Only sliders and progress with this value.
    pub fn with_value(self, value: f64) -> Self {
        Self {
            value: Some(value),
            ..self
        }
    }

    /// Only fields with exactly this in them.
    pub fn with_content(self, content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
            ..self
        }
    }

    /// Only those in a state.
    pub fn with(mut self, state: State) -> Self {
        self.with.push(state);
        self
    }

    /// Only those that aren't in a state.
    pub fn without(mut self, state: State) -> Self {
        self.without.push(state);
        self
    }

    /// Only one of them, by how many are before it.
    pub fn nth(self, index: usize) -> Self {
        Self {
            index: Some(index),
            ..self
        }
    }

    fn matches(&self, element: &Element) -> bool {
        self.role.is_none_or(|role| role == element.role)
            && self.name.as_ref().is_none_or(|name| match name {
                Name::Is(name) => element.name == *name,
                Name::Contains(part) => element.name.contains(part),
            })
            && self.hint.as_ref().is_none_or(|hint| *hint == element.hint)
            && (self.value.is_none() || self.value == element.value)
            && (self.content.is_none() || self.content == element.content)
            && self.with.iter().all(|state| element.is(*state))
            && !self.without.iter().any(|state| element.is(*state))
    }
}

impl From<&str> for Query {
    fn from(name: &str) -> Self {
        Self::default().with_name(name)
    }
}

impl From<&String> for Query {
    fn from(name: &String) -> Self {
        name.as_str().into()
    }
}

impl From<Role> for Query {
    fn from(role: Role) -> Self {
        Self {
            role: Some(role),
            ..Self::default()
        }
    }
}

impl From<&Self> for Query {
    fn from(query: &Self) -> Self {
        query.clone()
    }
}

impl Display for Query {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self.role {
            Some(role) => write!(f, "{role}")?,
            None => f.write_str("element")?,
        }
        match &self.name {
            Some(Name::Is(name)) => write!(f, " {name:?}")?,
            Some(Name::Contains(part)) => write!(f, " containing {part:?}")?,
            None => {}
        }
        if let Some(hint) = &self.hint {
            write!(f, " hint {hint:?}")?;
        }
        for state in &self.with {
            write!(f, " {state}")?;
        }
        for state in &self.without {
            write!(f, " not {state}")?;
        }
        if let Some(value) = self.value {
            write!(f, " {value}")?;
        }
        if let Some(content) = &self.content {
            write!(f, " with {content:?}")?;
        }
        match self.index {
            Some(index) => write!(f, " #{}", index + 1),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(depth: usize, role: Role, name: &str, states: &[State]) -> Element {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let number = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Element {
            role,
            name: name.to_owned(),
            hint: String::new(),
            states: states.to_vec(),
            value: None,
            content: None,
            area: Area {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
            is_pressable: false,
            window: 0,
            depth,
            path: OwnedObjectPath::try_from(format!("/{number}")).unwrap(),
        }
    }

    fn elements() -> Elements {
        Elements(vec![
            element(0, Role::Window, "Devices", &[]),
            element(1, Role::List, "", &[]),
            element(2, Role::ListItem, "Phone", &[]),
            element(3, Role::Button, "Revoke", &[State::Disabled]),
            element(2, Role::ListItem, "Tablet", &[]),
            element(3, Role::Button, "Revoke", &[State::Focused]),
            element(1, Role::Text, "Revoke", &[]),
        ])
    }

    #[test]
    fn finds_by_role_name_state_and_number() {
        let elements = elements();
        assert_eq!(elements.all("Revoke").len(), 3);
        assert_eq!(elements.all(Role::Button.named("Revoke")).len(), 2);
        assert_eq!(elements.all(Role::Button.named("Rev")).len(), 0);
        assert_eq!(elements.all(Role::ListItem.containing("e")).len(), 2);
        assert_eq!(elements.all(Role::ListItem).len(), 2);
        let second = &elements.0[5];
        let button = || Role::Button.named("Revoke");
        assert_eq!(elements.all(button().nth(1)), [second]);
        assert_eq!(elements.all(button().with(State::Focused)), [second]);
        assert_eq!(elements.all(button().without(State::Disabled)), [second]);
        assert!(!elements.has(button().nth(2)));
    }

    #[test]
    fn finds_what_is_around() {
        let elements = elements();
        let names: Vec<_> = elements
            .around(&elements.0[5])
            .map(|element| element.name.as_str())
            .collect();
        assert_eq!(names, ["Tablet", "", "Devices"]);
    }

    #[test]
    fn says_what_it_looks_for() {
        let query = Role::Button.containing("Rev").with(State::Focused).nth(1);
        let text = "button containing \"Rev\" focused #2";
        assert_eq!(query.to_string(), text);
        assert_eq!(Query::from("Revoke").to_string(), "element \"Revoke\"");
    }
}
