//! Changes to the tree of native views.

use std::{ops::Range, sync::Arc};

use thinpane_native::internal::Element;
use thinpane_text::TextLayout;

use crate::{
    app_components::ElementHandle,
    ffi::{
        Accessibility, Frame, Image, ModalAnimation, Offset, TextCursor, TextInput, TextLink,
        ViewData,
    },
    text::{LayoutHandle, TextContext},
};

/// The tag of the view that contains the app in its main window. It always exists.
pub const ROOT_TAG: i32 = 1;

/// The tag of the view that contains what shows errors, in a modal of the main window. It
/// always exists.
pub const ERRORS_ROOT_TAG: i32 = 11;

/// A change to the tree of native views. Tags identify views.
#[derive(Debug, Clone)]
pub enum MountOperation {
    /// Creates a view, to be inserted later in the same transaction.
    Create {
        tag: i32,
    },
    /// Deletes a view that has no parent any more.
    Delete {
        tag: i32,
    },
    /// Makes a view a modal, which covers the window wherever it is in the tree. It comes
    /// before `Insert` and `Update`.
    SetModal {
        tag: i32,
        animation: ModalAnimation,
    },
    /// Follows `Create` for one of the app's components, and `Update` if it may have
    /// changed.
    SetElement {
        tag: i32,
        element: Element,
        /// To lay out its text with.
        context: TextContext,
    },
    /// Adds a view to a parent, at an index among its children.
    Insert {
        tag: i32,
        parent: i32,
        index: usize,
        view: ViewData,
    },
    /// Takes a view out of its parent. It's deleted or inserted elsewhere later
    /// in the same transaction.
    Remove {
        tag: i32,
        parent: i32,
        index: usize,
    },
    Update {
        tag: i32,
        view: ViewData,
    },
    /// Follows `Insert`, and `Update` if it may have changed.
    SetAccessibility {
        tag: i32,
        /// None if there's nothing to tell.
        accessibility: Option<Box<Accessibility>>,
    },
    /// Follows `Insert` and `Update` for a `Text`.
    SetText {
        tag: i32,
        /// Where the text goes, relative to the view.
        area: Frame,
        layout: Arc<TextLayout>,
        selectable: bool,
        /// Behind what's selected. 0 if the app doesn't choose.
        selection_color: u32,
        /// Of the parts that have one of their own.
        cursors: Vec<TextCursor>,
    },
    /// Follows `SetText` if they may have changed. There are none after `Insert`.
    SetLinks {
        tag: i32,
        links: Vec<TextLink>,
    },
    /// Follows `Insert` and `Update` for an `Image`.
    SetImage {
        tag: i32,
        image: Image,
    },
    /// Follows `Insert` and `Update` for a `TextInput`.
    SetTextInput {
        tag: i32,
        input: Box<TextInput>,
        /// To lay out its text with.
        context: TextContext,
    },
    /// Scrolls a view that the app can have deleted meanwhile. This and those
    /// below come last in a transaction.
    ScrollTo {
        tag: i32,
        offset: Offset,
        /// Whether it takes a moment.
        animated: bool,
    },
    /// Scrolls to the right end if it's horizontal, and otherwise to the bottom.
    ScrollToEnd {
        tag: i32,
        animated: bool,
    },
    /// Shows a view's scrollbars for a moment.
    FlashScrollbars {
        tag: i32,
    },
    /// Gives a view the focus.
    Focus {
        tag: i32,
    },
    /// Takes the focus from a view, if it has it.
    Blur {
        tag: i32,
    },
    /// Points assistive tools to a view, if there are any.
    PointTo {
        tag: i32,
    },
    /// Changes what's in a `TextInput`, unless the user did meanwhile.
    EditText {
        tag: i32,
        /// How many of the user's changes the app knew of.
        event_count: i32,
        text: Option<String>,
        /// Counted like JavaScript does.
        selection: Option<Range<usize>>,
    },
}

pub struct Transaction {
    pub operations: Vec<MountOperation>,
    pub text: TextContext,
}

impl Transaction {
    pub fn create(&mut self, tag: i32) {
        self.operations.push(MountOperation::Create { tag });
    }

    pub fn set_modal(&mut self, tag: i32, animation: ModalAnimation) {
        self.operations
            .push(MountOperation::SetModal { tag, animation });
    }

    pub fn set_element(&mut self, tag: i32, element: &ElementHandle) {
        self.operations.push(MountOperation::SetElement {
            tag,
            element: element.element.clone(),
            context: self.text.clone(),
        });
    }

    pub fn delete_view(&mut self, tag: i32) {
        self.operations.push(MountOperation::Delete { tag });
    }

    pub fn insert(&mut self, tag: i32, parent: i32, index: i32, view: ViewData) {
        self.operations.push(MountOperation::Insert {
            tag,
            parent,
            index: child_index(index),
            view,
        });
    }

    pub fn remove(&mut self, tag: i32, parent: i32, index: i32) {
        self.operations.push(MountOperation::Remove {
            tag,
            parent,
            index: child_index(index),
        });
    }

    pub fn update(&mut self, tag: i32, view: ViewData) {
        self.operations.push(MountOperation::Update { tag, view });
    }

    pub fn scroll_to(&mut self, tag: i32, offset: Offset, animated: bool) {
        self.operations.push(MountOperation::ScrollTo {
            tag,
            offset,
            animated,
        });
    }

    pub fn scroll_to_end(&mut self, tag: i32, animated: bool) {
        self.operations
            .push(MountOperation::ScrollToEnd { tag, animated });
    }

    pub fn flash_scrollbars(&mut self, tag: i32) {
        self.operations
            .push(MountOperation::FlashScrollbars { tag });
    }

    pub fn focus(&mut self, tag: i32) {
        self.operations.push(MountOperation::Focus { tag });
    }

    pub fn blur(&mut self, tag: i32) {
        self.operations.push(MountOperation::Blur { tag });
    }

    pub fn point_to(&mut self, tag: i32) {
        self.operations.push(MountOperation::PointTo { tag });
    }

    pub fn set_text(
        &mut self,
        tag: i32,
        area: Frame,
        layout: &LayoutHandle,
        selectable: bool,
        selection_color: u32,
        cursors: Vec<TextCursor>,
    ) {
        self.operations.push(MountOperation::SetText {
            tag,
            area,
            layout: layout.0.clone(),
            selectable,
            selection_color,
            cursors,
        });
    }

    pub fn set_accessibility(&mut self, tag: i32, accessibility: Accessibility) {
        let is_plain = accessibility == Accessibility::default();
        self.operations.push(MountOperation::SetAccessibility {
            tag,
            accessibility: (!is_plain).then(|| Box::new(accessibility)),
        });
    }

    pub fn set_links(&mut self, tag: i32, links: Vec<TextLink>) {
        self.operations
            .push(MountOperation::SetLinks { tag, links });
    }

    pub fn set_image(&mut self, tag: i32, image: Image) {
        self.operations
            .push(MountOperation::SetImage { tag, image });
    }

    pub fn set_text_input(&mut self, tag: i32, input: TextInput) {
        self.operations.push(MountOperation::SetTextInput {
            tag,
            input: Box::new(input),
            context: self.text.clone(),
        });
    }

    pub fn edit_text(
        &mut self,
        tag: i32,
        event_count: i32,
        has_text: bool,
        text: String,
        start: i32,
        end: i32,
    ) {
        // React Native has negative numbers for no selection.
        let selection = usize::try_from(start).ok().map(|start| {
            let end = usize::try_from(end).unwrap_or(start);
            start..end.max(start)
        });
        self.operations.push(MountOperation::EditText {
            tag,
            event_count,
            text: has_text.then_some(text),
            selection,
        });
    }
}

fn child_index(index: i32) -> usize {
    usize::try_from(index).expect("Fabric's child indexes aren't negative")
}
