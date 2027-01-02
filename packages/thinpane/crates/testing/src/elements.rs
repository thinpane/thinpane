//! What's in an app's windows, as screen readers are told.

use std::fmt::{self, Display, Formatter, Write as _};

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
    Terminal "terminal" 60,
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

    /// What's printed after its name.
    fn details(&self) -> Vec<String> {
        let mut details = Vec::new();
        if !self.hint.is_empty() {
            details.push(format!("hint {:?}", self.hint));
        }
        details.extend(self.states.iter().map(ToString::to_string));
        details.extend(self.value.map(|value| value.to_string()));
        if let Some(content) = &self.content
            && !content.is_empty()
        {
            details.push(format!("with {content:?}"));
        }
        details
    }
}

impl Display for Element {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "{} {:?}", self.role, self.name)?;
        for detail in self.details() {
            write!(f, " {detail}")?;
        }
        Ok(())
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

    /// Those that a query is about, with what's in them. They're printed one below the other.
    pub(crate) fn parts(&self, query: &Query) -> Self {
        let mut parts = Vec::new();
        // Where the next can start, as one can be in another.
        let mut next = 0;
        for found in self.all(query) {
            let start = self.position(found);
            if start < next {
                continue;
            }
            let inside = self.0[start + 1..].iter();
            let count = inside.take_while(|other| other.depth > found.depth).count();
            next = start + 1 + count;
            parts.extend(self.0[start..next].iter().map(|element| Element {
                depth: element.depth - found.depth,
                ..element.clone()
            }));
        }
        Self(parts)
    }

    /// Those that a query that finds nothing may be about, from the likeliest.
    pub(crate) fn closest(&self, query: &Query) -> Vec<&Element> {
        let mut closest: Vec<_> = self
            .iter()
            .map(|element| (query.likeness(element), element))
            .filter(|(likeness, _)| *likeness >= LIKE)
            .collect();
        // Those with the role first, if they're equally close.
        closest.sort_by(|(a, one), (b, other)| {
            let has_role = |element: &Element| query.role == Some(element.role);
            b.total_cmp(a).then(has_role(other).cmp(&has_role(one)))
        });
        closest.into_iter().map(|(_, element)| element).collect()
    }

    /// Writes an element so that only it is found, and what else tells it apart.
    pub(crate) fn tell(&self, element: &Element) -> String {
        let query = element.role.named(&element.name);
        let mut text = query.to_string();
        let same = self.all(query);
        if same.len() > 1 {
            let before = same.iter().take_while(|other| other.path != element.path);
            let _ = write!(text, " #{}", before.count() + 1);
        }
        // Not as a part of what finds it, which would count only those that have it too.
        let details = element.details();
        if !details.is_empty() {
            let _ = write!(text, " ({})", details.join(" "));
        }
        let mut around = self.around(element);
        // Everything is in the window, if there's only one.
        let has_windows = self.all(Role::Window).len() > 1;
        let says_where = |around: &&Element| {
            !around.name.is_empty() && (has_windows || around.role != Role::Window)
        };
        if let Some(around) = around.find(says_where) {
            let _ = write!(text, " in {} {:?}", around.role, around.name);
        }
        text
    }

    /// What's in front of the rest of a window, which the app says nothing about meanwhile.
    pub(crate) fn modal(&self) -> Option<&Element> {
        self.iter()
            .filter(|element| element.is(State::Modal))
            .last()
    }

    fn position(&self, element: &Element) -> usize {
        let index = self.0.iter().position(|other| other.path == element.path);
        index.unwrap_or(0)
    }

    /// Those around an element, from the closest.
    pub(crate) fn around(&self, element: &Element) -> impl Iterator<Item = &Element> {
        let mut depth = element.depth;
        let before = self.0[..self.position(element)].iter().rev();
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

/// How alike names have to be for one to be meant instead of the other, up to 1.
const LIKE: f64 = 0.6;

/// How short a name can be to be looked for as a part of others.
const SHORTEST_PART: usize = 3;

#[derive(Debug, Clone, PartialEq)]
enum Name {
    Is(String),
    Contains(String),
}

/// Which element is meant. A name alone is enough if only one element has it:
///
/// ```
/// # use thinpane_testing::{Query, Role::{Button, Dialog}, State::Focused};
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

    /// The same, whichever number it has.
    pub(crate) fn without_number(&self) -> Self {
        Self {
            index: None,
            ..self.clone()
        }
    }

    /// How close an element is to what's looked for, up to 1.
    fn likeness(&self, element: &Element) -> f64 {
        let Some(Name::Is(name) | Name::Contains(name)) = &self.name else {
            return if self.role == Some(element.role) {
                1.0
            } else {
                0.0
            };
        };
        let [name, other] = [name, &element.name].map(|name| name.to_lowercase());
        let [length, other_length] = [&name, &other].map(|name| name.chars().count());
        let (short, long) = (length.min(other_length), length.max(other_length));
        if name == other {
            1.0
        } else if short >= SHORTEST_PART && (name.contains(&other) || other.contains(&name)) {
            LIKE + (1.0 - LIKE) * short as f64 / long as f64
        } else if (short as f64) < LIKE * long as f64 {
            // They can't be, and comparing long ones is slow.
            0.0
        } else {
            strsim::normalized_damerau_levenshtein(&name, &other)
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
    fn takes_parts_out() {
        let elements = elements();
        let parts = |query: Query| elements.parts(&query).to_string();
        let phone = "list item \"Phone\"\n  button \"Revoke\" disabled\n";
        assert_eq!(parts(Role::ListItem.named("Phone")), phone);
        let buttons = "button \"Revoke\" disabled\nbutton \"Revoke\" focused\n";
        assert_eq!(parts(Role::Button.into()), buttons);
        // What's in another isn't there twice.
        assert_eq!(parts(Query::default()), elements.to_string());
    }

    #[test]
    fn finds_what_may_be_meant() {
        let mut elements = elements();
        let closest = |query: Query| {
            let closest = elements.closest(&query);
            closest.iter().map(ToString::to_string).collect::<Vec<_>>()
        };
        assert_eq!(closest("Tablets".into()), ["list item \"Tablet\""]);
        assert_eq!(closest("phone".into()), ["list item \"Phone\""]);
        assert_eq!(closest("My phone".into()), ["list item \"Phone\""]);
        assert!(closest("Send".into()).is_empty());
        assert!(closest(Role::Dialog.into()).is_empty());
        assert_eq!(closest(Role::ListItem.into()).len(), 2);
        // With the same name, first those with the role.
        let texts = closest(Role::Text.named("Revoke").with(State::Focused));
        assert_eq!(texts[0], "text \"Revoke\"");
        assert_eq!(texts.len(), 3);

        let tell = |index: usize| elements.tell(&elements.0[index]);
        assert_eq!(tell(2), "list item \"Phone\"");
        let second = "button \"Revoke\" #2 (focused) in list item \"Tablet\"";
        assert_eq!(tell(5), second);
        assert_eq!(elements.modal(), None);
        elements.0[1].states.push(State::Modal);
        assert_eq!(elements.modal(), Some(&elements.0[1]));
    }

    #[test]
    fn says_what_it_looks_for() {
        let query = Role::Button.containing("Rev").with(State::Focused).nth(1);
        let text = "button containing \"Rev\" focused #2";
        assert_eq!(query.to_string(), text);
        assert_eq!(Query::from("Revoke").to_string(), "element \"Revoke\"");
    }
}
