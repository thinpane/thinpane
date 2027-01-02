//! What Rust and C++ share.

#![expect(clippy::too_many_arguments, reason = "an instance needs them all")]

use crate::{
    Script,
    app_components::{AppComponents, ElementHandle, FoundView},
    app_modules::{AppModules, copy_bytes},
    blobs::Blobs,
    debugger::DebuggerEvents,
    delegate::Events,
    requests::Requests,
    sockets::{Sockets, encode_base64},
    text::{LayoutHandle, TextContext, change_runs},
    transaction::Transaction,
};

#[cxx::bridge(namespace = "thinpane")]
pub mod ffi {
    /// An error JavaScript didn't catch.
    #[derive(Debug, Clone)]
    struct JsError {
        message: String,
        stack: Vec<StackFrame>,
        is_fatal: bool,
    }

    #[derive(Debug, Clone)]
    struct StackFrame {
        function: String,
        file: String,
        line: i32,
        column: i32,
    }

    /// Where an app's layout starts.
    #[derive(Debug)]
    enum LayoutDirection {
        LeftToRight,
        RightToLeft,
        /// The same, and what styles call left is on the right too.
        Mirrored,
    }

    /// A window's size in logical pixels, how many physical pixels each is, how much
    /// larger than usual the user wants text, and the app's direction. The screen is the
    /// one that the window is on, in the same pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct WindowMetrics {
        width: f32,
        height: f32,
        screen_width: f32,
        screen_height: f32,
        scale: f32,
        font_scale: f32,
        direction: LayoutDirection,
    }

    /// What a view needs to be drawn, and found under the pointer.
    #[derive(Debug, Clone, PartialEq)]
    struct ViewData {
        frame: Frame,
        /// Around the center of the frame.
        transform: Transform,
        /// Whether it and what's in it are neither shown nor touched.
        hidden: bool,
        /// 0xAARRGGBB.
        background_color: u32,
        /// From front to back.
        backgrounds: Vec<Background>,
        /// From front to back.
        shadows: Vec<BoxShadow>,
        /// Applied in order to the view with everything in it.
        filters: Vec<Filter>,
        /// Applied in order to what's behind the view.
        backdrop_filters: Vec<Filter>,
        opacity: f32,
        /// How it mixes with what's behind it.
        blend_mode: BlendMode,
        /// Whether what's in it only mixes with the rest of what's in it.
        isolated: bool,
        corner_radii: CornerRadii,
        /// Whole numbers of physical pixels, inside the frame.
        border_widths: Edges,
        border_colors: EdgeColors,
        border_style: BorderStyle,
        outline: Outline,
        /// Whether what's in it is cut off at the inside of its border.
        clips: bool,
        pointer_events: PointerEvents,
        /// How far outside of its frame it can be touched.
        hit_slop: Edges,
        /// `Auto` is the parent's.
        cursor: Cursor,
        /// Whether the keyboard can go to it.
        focusable: bool,
        /// Whether files can be dropped on it.
        accepts_drops: bool,
        selection_role: SelectionRole,
        /// The row itself, or those a list was asked for with [`Instance::rows_unmounted`].
        selection_rows: Vec<SelectionRow>,
        /// Whether fingers on a touchpad can pull it down to refresh what's in it.
        can_be_pulled: bool,
        scrolling: Scrolling,
        snapping: Snapping,
    }

    /// What a view is for selecting across texts.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum SelectionRole {
        None,
        /// The mouse can select across the texts in it.
        Area,
        /// The same for a list that doesn't have all of its rows mounted.
        List,
        /// One of those rows.
        Row,
    }

    /// A row of a list, and where it is in the data. That's negative if it isn't there.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct SelectionRow {
        id: String,
        index: i32,
    }

    /// What's selected in a list, from one row to another. What's between them has to come
    /// from the app.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct SelectedRows {
        /// Whether it starts before all rows, instead of in the first one here.
        from_start: bool,
        first: String,
        /// What's selected in it.
        before: String,
        /// Whether it ends after all rows.
        to_end: bool,
        last: String,
        after: String,
    }

    /// How a modal opens and closes.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum ModalAnimation {
        None,
        Fade,
        Slide,
    }

    /// What the mouse looks like, with the names CSS has.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Cursor {
        Auto,
        Alias,
        AllScroll,
        Cell,
        ColResize,
        ContextMenu,
        Copy,
        Crosshair,
        Default,
        EResize,
        EWResize,
        Grab,
        Grabbing,
        Help,
        Move,
        NEResize,
        NESWResize,
        NResize,
        NSResize,
        NWResize,
        NWSEResize,
        NoDrop,
        None,
        NotAllowed,
        Pointer,
        Progress,
        RowResize,
        SResize,
        SEResize,
        SWResize,
        Text,
        Url,
        WResize,
        Wait,
        ZoomIn,
        ZoomOut,
    }

    /// A position relative to the parent, and a size, in logical pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Frame {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    }

    /// Moves a point to `(xx * x + yx * y + x0, xy * x + yy * y + y0)`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Transform {
        xx: f32,
        xy: f32,
        yx: f32,
        yy: f32,
        x0: f32,
        y0: f32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct CornerRadii {
        top_left: CornerRadius,
        top_right: CornerRadius,
        bottom_right: CornerRadius,
        bottom_left: CornerRadius,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct CornerRadius {
        horizontal: f32,
        vertical: f32,
    }

    /// A length for each side, in logical pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Edges {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    }

    /// 0xAARRGGBB.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct EdgeColors {
        left: u32,
        top: u32,
        right: u32,
        bottom: u32,
    }

    #[derive(Debug, Clone, Copy)]
    enum BorderStyle {
        Solid,
        Dotted,
        Dashed,
    }

    /// A border around the view that takes no space.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Outline {
        /// A whole number of physical pixels.
        width: f32,
        /// How far it is from the frame.
        offset: f32,
        /// 0xAARRGGBB.
        color: u32,
        style: BorderStyle,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Offset {
        x: f32,
        y: f32,
    }

    /// How a `ScrollView` scrolls. Other views have a range of zero.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Scrolling {
        /// How far its content can move.
        range: Offset,
        /// Which way items and the end of the content are looked for.
        horizontal: bool,
        /// Whether it starts on the right, though its offset is still from the left.
        is_mirrored: bool,
        /// Whether the user can scroll it.
        enabled: bool,
        /// From which item on what's visible stays in place when items before it
        /// change. Negative if nothing does.
        keeps_from: i32,
        /// How close to the start it follows new items there instead.
        follows_within: f32,
        has_horizontal_bar: bool,
        has_vertical_bar: bool,
        /// Whether they show all the time.
        keeps_bars: bool,
        /// They're black otherwise.
        has_white_bars: bool,
        /// How much of its speed is left after each millisecond, once it's let go.
        deceleration_rate: f32,
    }

    /// Where a `ScrollView` stops, from where it starts. It can always stop at the
    /// start and the end too, unless it scrolls freely there.
    #[derive(Debug, Clone, PartialEq)]
    struct Snapping {
        /// If there are any, the rest is only for those.
        offsets: Vec<f32>,
        /// It stops at multiples of this, moved back by `shift`. Zero if it doesn't.
        interval: f32,
        shift: f32,
        /// Whether it scrolls freely before the first of the offsets, and after the last.
        is_free_before: bool,
        is_free_after: bool,
        /// Whether a swipe goes no further than to the next one.
        one_at_a_time: bool,
    }

    /// Changes what a view looks like, as the CSS filter of the same name.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Filter {
        kind: FilterKind,
        /// Degrees for `HueRotate`, the standard deviation for `Blur` and
        /// `DropShadow`, and otherwise 1 for 100%.
        amount: f32,
        /// Where a `DropShadow` is, and its color as 0xAARRGGBB.
        offset: Offset,
        color: u32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct BoxShadow {
        x: f32,
        y: f32,
        blur: f32,
        spread: f32,
        /// 0xAARRGGBB.
        color: u32,
        /// Inside the border instead of around the view.
        inset: bool,
    }

    /// Some logical pixels plus a fraction of another length.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Length {
        points: f32,
        fraction: f32,
    }

    /// A gradient that's repeated to fill the view.
    #[derive(Debug, Clone, PartialEq)]
    struct Background {
        gradient: Gradient,
        /// Fractions are of the inside of the border.
        width: Length,
        height: Length,
        /// Where one of them is, from the top left of the inside of the border.
        /// Fractions are of the space around it.
        x: Length,
        y: Length,
        repeat_x: Repeat,
        repeat_y: Repeat,
    }

    #[derive(Debug, Clone, Copy)]
    enum Repeat {
        Repeat,
        /// As many as fit, with space in between.
        Space,
        /// As many as about fit, resized to fill it.
        Round,
        NoRepeat,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Gradient {
        direction: GradientDirection,
        /// In degrees clockwise, for `Angle`. Zero is up.
        angle: f32,
        /// These are for `Circle` and `Ellipse`.
        radial_size: RadialSize,
        center_x: Length,
        center_y: Length,
        /// For `RadialSize::Radii`.
        radius_x: Length,
        radius_y: Length,
        stops: Vec<ColorStop>,
    }

    #[derive(Debug, Clone, Copy)]
    enum GradientDirection {
        Angle,
        TopRight,
        BottomRight,
        TopLeft,
        BottomLeft,
        /// From a center outwards.
        Circle,
        Ellipse,
    }

    /// Where a radial gradient ends.
    #[derive(Debug, Clone, Copy)]
    enum RadialSize {
        ClosestSide,
        FarthestSide,
        ClosestCorner,
        FarthestCorner,
        Radii,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct ColorStop {
        /// 0xAARRGGBB.
        color: u32,
        /// Whether it only tells where the colors around it are mixed equally.
        is_hint: bool,
        has_position: bool,
        position: Length,
    }

    #[derive(Debug, Clone, Copy)]
    enum FilterKind {
        Blur,
        Brightness,
        Contrast,
        DropShadow,
        Grayscale,
        HueRotate,
        Invert,
        Opacity,
        Saturate,
        Sepia,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum BlendMode {
        Normal,
        Multiply,
        Screen,
        Overlay,
        Darken,
        Lighten,
        ColorDodge,
        ColorBurn,
        HardLight,
        SoftLight,
        Difference,
        Exclusion,
        Hue,
        Saturation,
        Color,
        Luminosity,
        PlusLighter,
    }

    /// A `TextInput`. The colors are 0xAARRGGBB, or zero for the default.
    #[derive(Debug, Clone, PartialEq)]
    struct TextInput {
        /// What the app last said its text is.
        runs: Vec<TextRun>,
        /// The text it was measured with.
        measured_text: String,
        /// How many of the user's changes the app knew of.
        event_count: i32,
        /// Where the text goes, relative to the view.
        area: Frame,
        /// How many physical pixels a logical one is.
        scale: f32,
        /// How text looks in it, unless a run is different.
        style: TextRun,
        paragraph: TextParagraph,
        placeholder: String,
        placeholder_color: u32,
        cursor_color: u32,
        selection_color: u32,
        /// How much can be typed, counted like JavaScript does.
        max_length: usize,
        multiline: bool,
        /// Whether its characters aren't shown.
        secret: bool,
        hides_cursor: bool,
        /// Whether the right mouse button opens no menu.
        hides_menu: bool,
        selects_on_focus: bool,
        submit_behavior: SubmitBehavior,
        /// Whether the app wants to know what's pasted.
        reports_pastes: bool,
        /// The MIME types of the files that the app takes when they're pasted.
        paste_types: Vec<String>,
    }

    /// What the user pasted in a `TextInput`.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct Paste {
        /// Empty if there's none.
        text: String,
        files: Vec<FileBlob>,
        directories: Vec<Directory>,
    }

    /// Like JavaScript's `File`.
    #[derive(Debug, Clone, PartialEq)]
    struct FileBlob {
        blob_id: String,
        size: f64,
        /// Its MIME type, or empty.
        kind: String,
        name: String,
        /// In milliseconds since 1970.
        last_modified: f64,
        /// Its address, or empty if it isn't on the disk, like `path`.
        uri: String,
        path: String,
    }

    /// What another app's drag does to a view that files can be dropped on.
    #[derive(Debug, Clone, PartialEq)]
    struct DragEvent {
        action: DragAction,
        target: i32,
        /// In the window, like `y`.
        x: f32,
        y: f32,
        /// Only there once they're dropped, like `directories`.
        files: Vec<FileBlob>,
        directories: Vec<Directory>,
    }

    #[derive(Debug, Clone, PartialEq)]
    struct Directory {
        name: String,
        uri: String,
        path: String,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum DragAction {
        Enter,
        Leave,
        Drop,
    }

    /// What Enter does.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum SubmitBehavior {
        NewLine,
        Submit,
        SubmitAndBlur,
    }

    /// What the user did in a `TextInput`, and how that left it.
    #[derive(Debug, Clone, PartialEq)]
    struct TextInputEvent {
        kind: TextInputEventKind,
        /// What was typed, `\n`, or nothing for Backspace.
        key: String,
        text: String,
        /// Counted like JavaScript does.
        selection_start: i32,
        selection_end: i32,
        /// How many times the user has changed the text.
        event_count: i32,
        content_width: f32,
        content_height: f32,
        scroll: Offset,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum TextInputEventKind {
        /// The app isn't told, but the text is measured again.
        Measure,
        Change,
        Select,
        /// The text got larger or smaller.
        Resize,
        Scroll,
        /// Comes before what it changes.
        Key,
        Submit,
        /// It lost the focus.
        EndEditing,
    }

    /// What an `Image` shows.
    #[derive(Debug, Clone, PartialEq)]
    struct Image {
        source: ImageSource,
        /// How many of its pixels are a logical pixel at its own size.
        scale: f32,
        resize_mode: ResizeMode,
        /// Where it goes, relative to the view.
        area: Frame,
        /// The standard deviation, in logical pixels.
        blur: f32,
        is_tinted: bool,
        /// The color of all its pixels if it's tinted. Their opacity stays.
        tint: u32,
        /// What's shown until the image is there.
        default_source: ImageSource,
        default_scale: f32,
    }

    /// Where an image is, and how to ask a server for it.
    #[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
    struct ImageSource {
        /// Empty if there's no image.
        uri: String,
        /// Empty for `GET`.
        method: String,
        /// In alphabetical order.
        headers: Vec<HttpHeader>,
        body: String,
        cache: CacheMode,
    }

    /// Whether an image from the web can come from the disk.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    enum CacheMode {
        /// As long as its server allows.
        #[default]
        Default,
        /// Never.
        Reload,
        /// Even if it's too old.
        ForceCache,
        /// Even if it's too old, and it isn't downloaded.
        OnlyIfCached,
    }

    /// An image that's in memory, on disk or both.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct CachedImage {
        uri: String,
        is_in_memory: bool,
        is_on_disk: bool,
    }

    /// How large an image is, and where in its area.
    #[derive(Debug, Clone, Copy, Hash)]
    enum ResizeMode {
        /// Fills the area, and is cut off where it's too long.
        Cover,
        /// As large as fits.
        Contain,
        Stretch,
        /// Its own size, or as large as fits.
        Center,
        /// Its own size or as large as fits, repeated from the top left.
        Repeat,
        /// Its own size, from the top left.
        None,
    }

    /// What assistive tools, like screen readers, are told about a view.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct Accessibility {
        /// The `nativeID`, for `labelled_by`.
        id: String,
        /// Whether it's a single thing, together with the text in it.
        is_element: bool,
        /// One of React Native's names, or empty.
        role: String,
        label: String,
        /// The ids of the views whose text is its label.
        labelled_by: Vec<String>,
        hint: String,
        /// With all that's in it.
        is_hidden: bool,
        /// Only the view itself.
        is_ignored: bool,
        /// Whether nothing next to it can be used.
        is_modal: bool,
        live_region: LiveRegion,
        is_disabled: bool,
        is_busy: bool,
        is_read_only: bool,
        selected: Toggle,
        expanded: Toggle,
        checked: Toggle,
        value: OptionalNumber,
        min_value: OptionalNumber,
        max_value: OptionalNumber,
        /// Instead of the number.
        value_text: String,
        is_pressable: bool,
        /// What else can be done with it.
        actions: Vec<AccessibilityAction>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct AccessibilityAction {
        /// One of React Native's, or the app's own.
        name: String,
        /// Empty if there's none.
        label: String,
    }

    /// A part of a `Text` that can be pressed on its own.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct TextLink {
        tag: i32,
        /// One of React Native's names.
        role: String,
        text: String,
        /// The indexes of the runs it consists of.
        runs: Vec<usize>,
    }

    /// What the mouse looks like over a part of a `Text`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct TextCursor {
        run: usize,
        cursor: Cursor,
    }

    /// Whether changes in a view are read aloud.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    enum LiveRegion {
        #[default]
        None,
        /// Once nothing else is.
        Polite,
        /// At once.
        Assertive,
    }

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    enum Toggle {
        /// It has no such state.
        #[default]
        Unknown,
        Off,
        On,
        Mixed,
    }

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    struct OptionalNumber {
        is_set: bool,
        number: i32,
    }

    /// When the user starts to move the content of a `ScrollView` directly, or it starts or
    /// stops moving by itself.
    #[derive(Debug, Clone, Copy)]
    enum ScrollPhase {
        DragStart,
        MomentumStart,
        MomentumEnd,
    }

    /// Which of a view and its children can be touched.
    #[derive(Debug, Clone, Copy)]
    enum PointerEvents {
        Auto,
        None,
        /// Only its children.
        BoxNone,
        /// Only the view itself.
        BoxOnly,
    }

    #[derive(Debug, Clone, Copy)]
    enum TouchPhase {
        Start,
        Move,
        End,
        Cancel,
    }

    /// A finger that presses, or the mouse. Positions are in logical pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Touch {
        phase: TouchPhase,
        /// Zero is the mouse, and fingers have the lowest numbers that are free.
        finger: i32,
        /// The view the touch started on. Later phases go to the same one, even
        /// if it's deleted in between.
        target: i32,
        /// Relative to the window.
        x: f32,
        y: f32,
        /// Relative to the target.
        local_x: f32,
        local_y: f32,
    }

    /// What the mouse or a finger does, for pointer events. Unlike touches, they're about
    /// any button and none, and go to the view that's under it now.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct PointerEvent {
        action: PointerAction,
        /// The same as for touches.
        finger: i32,
        /// Whether it's the mouse, or the first finger.
        is_primary: bool,
        /// The window's root view if there's no other under it.
        target: i32,
        /// Relative to the window.
        x: f32,
        y: f32,
        /// Relative to the target.
        local_x: f32,
        local_y: f32,
        /// The one that changed, numbered like on the web, or -1.
        button: i32,
        /// All that are held, as bits like on the web.
        buttons: i32,
        modifiers: Modifiers,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum PointerAction {
        /// Includes buttons that change while others are held.
        Move,
        Down,
        Up,
        /// The main button went down and up on the same view.
        Click,
        /// Another view is under it, but it didn't move.
        Enter,
        /// It isn't over any view anymore.
        Leave,
        /// The buttons that are held won't be heard of again.
        Cancel,
    }

    /// The keys held together with others.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    struct Modifiers {
        ctrl: bool,
        shift: bool,
        alt: bool,
        /// The Windows key, or Command on macOS.
        meta: bool,
    }

    /// When a shortcut runs, besides when its keys go down.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    struct ShortcutOptions {
        /// Also for keys that the text field with the focus would use.
        while_typing: bool,
        /// Again and again while they're held.
        repeats: bool,
    }

    /// A key that went down or up, with the names the web has for it.
    struct KeyPress {
        is_down: bool,
        /// What it types, or its name.
        key: String,
        /// Where it is, as the name it has on an American keyboard.
        code: String,
        modifiers: Modifiers,
        /// Whether it's still held since the last time.
        is_repeated: bool,
    }

    /// Text with a single style, or a view in it.
    #[derive(Debug, Clone, PartialEq)]
    struct TextRun {
        text: String,
        is_view: bool,
        view_width: f32,
        view_height: f32,
        /// Empty for the default.
        font_family: String,
        font_size: f32,
        font_weight: u16,
        italic: bool,
        letter_spacing: f32,
        /// Zero for the font's own.
        line_height: f32,
        /// As in CSS's `font-feature-settings`. Empty for the font's own.
        font_features: String,
        transform: TextTransform,
        /// Of everything that's drawn, from 0 to 1.
        opacity: f32,
        /// This and the other colors are 0xAARRGGBB.
        color: u32,
        background_color: u32,
        underline: bool,
        strikethrough: bool,
        decoration_style: TextDecorationStyle,
        decoration_color: u32,
        shadow_color: u32,
        shadow_offset: Offset,
        shadow_radius: f32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum TextTransform {
        None,
        Uppercase,
        Lowercase,
        Capitalize,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum TextDecorationStyle {
        Solid,
        Double,
        Dotted,
        Dashed,
        Wavy,
    }

    /// A line of text, as `onTextLayout` describes it.
    #[derive(Debug, Clone)]
    struct TextLine {
        text: String,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        ascender: f32,
        descender: f32,
        cap_height: f32,
        x_height: f32,
    }

    /// Where a view in text is.
    #[derive(Debug, Clone, Copy)]
    struct TextView {
        /// The index of its run.
        run: usize,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    struct TextParagraph {
        alignment: TextAlignment,
        /// Zero for no limit.
        max_lines: usize,
        ellipsize_mode: EllipsizeMode,
        vertical_alignment: TextAlignmentVertical,
        direction: WritingDirection,
        line_break: LineBreak,
        /// Whether letters get smaller to fit.
        fits: bool,
        /// How small the largest letters may get.
        min_font_size: f32,
        /// The same as a part of their size. The larger of the two counts.
        min_font_scale: f32,
    }

    /// The space a text has.
    #[derive(Debug, Clone, Copy)]
    struct TextBounds {
        min_width: f32,
        max_width: f32,
        min_height: f32,
        max_height: f32,
        scale: f32,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum TextAlignmentVertical {
        Top,
        Center,
        Bottom,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum WritingDirection {
        Auto,
        LeftToRight,
        RightToLeft,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum LineBreak {
        Strict,
        Normal,
        Loose,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum EllipsizeMode {
        Tail,
        Head,
        Middle,
        Clip,
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum TextAlignment {
        Left,
        Center,
        Right,
        Justified,
    }

    /// An HTTP request from JavaScript.
    struct HttpRequest {
        method: String,
        url: String,
        headers: Vec<HttpHeader>,
        body: RequestBody,
        /// Zero for none.
        timeout_ms: f64,
        /// Whether it sends cookies, and keeps those it gets.
        uses_cookies: bool,
        response_kind: ResponseKind,
        reports_progress: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    struct HttpHeader {
        name: String,
        value: String,
    }

    /// A form can have any number of parts, and other bodies have one or none.
    struct RequestBody {
        is_form: bool,
        parts: Vec<BodyPart>,
    }

    struct BodyPart {
        /// The request's, if it isn't a form and doesn't have them itself.
        headers: Vec<HttpHeader>,
        kind: BodyKind,
        /// Text, base64 or a file's address.
        data: String,
        /// If it's a blob.
        blob: BlobSlice,
    }

    enum BodyKind {
        Text,
        Base64,
        Blob,
        File,
    }

    /// What JavaScript wants the data of a response as.
    #[derive(Debug, Clone, Copy)]
    enum ResponseKind {
        Text,
        Base64,
        Blob,
    }

    /// A part of a blob, in bytes. The numbers are JavaScript's.
    struct BlobSlice {
        id: String,
        offset: f64,
        size: f64,
    }

    /// What a new blob is made of.
    struct BlobPart {
        is_text: bool,
        text: String,
        /// If it isn't text.
        blob: BlobSlice,
    }

    /// The desktop's light or dark mode.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ColorScheme {
        Light,
        Dark,
    }

    /// What the user chose in the desktop's settings.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Preferences {
        color_scheme: ColorScheme,
        reduced_motion: bool,
        high_contrast: bool,
        /// 0xAARRGGBB.
        accent_color: u32,
        /// For what's on top of it.
        accent_text_color: u32,
    }

    /// How large a window is when it opens, how small the user can make it, in logical
    /// pixels, and who draws its title bar.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct WindowShape {
        width: f32,
        height: f32,
        min_width: f32,
        min_height: f32,
        /// Whether the app does.
        has_custom_title_bar: bool,
    }

    /// How a window is shown, which the app and the user can change.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    struct WindowState {
        is_maximized: bool,
        is_full_screen: bool,
        /// How much of the left of the app's own title bar the system's buttons cover, in
        /// logical pixels.
        title_bar_inset: u32,
    }

    /// A value that JavaScript and an app's own modules or components pass to each other.
    /// What's in an array or an object comes right after it, and each property after its
    /// name.
    struct Token {
        kind: TokenKind,
        /// Or 1 if it's `true`.
        number: f64,
        text: String,
        bytes: Vec<u8>,
        /// How many items or properties there are.
        length: usize,
    }

    enum TokenKind {
        Null,
        Boolean,
        Number,
        Text,
        Bytes,
        Array,
        Object,
    }

    /// One that JavaScript can call.
    struct ModuleFunction {
        name: String,
        /// Whether JavaScript gets a promise.
        is_task: bool,
    }

    extern "Rust" {
        type AppModules;
        fn set_elements(self: &AppModules, elements: UniquePtr<Elements>);
        fn has(self: &AppModules, module: &str) -> bool;
        fn functions(self: &AppModules, module: &str) -> Vec<ModuleFunction>;
        fn events(self: &AppModules, module: &str) -> Vec<String>;
        fn connect(
            self: &AppModules,
            module: &str,
            event: &str,
            listeners: UniquePtr<EventListeners>,
        );
        fn call(
            self: &AppModules,
            module: &str,
            function: &str,
            arguments: Vec<Token>,
        ) -> Result<Vec<Token>>;
        fn start(
            self: &AppModules,
            module: &str,
            function: &str,
            arguments: Vec<Token>,
            promise: UniquePtr<ValuePromise>,
        );
        fn copy_bytes(bytes: &[u8]) -> Vec<u8>;

        type AppComponents;
        fn has(self: &AppComponents, component: &str) -> bool;
        fn names(self: &AppComponents) -> Vec<String>;
        fn is_nested(self: &AppComponents, component: &str) -> bool;
        fn make(
            self: &AppComponents,
            component: &str,
            properties: Vec<Token>,
        ) -> Box<ElementHandle>;

        #[cxx_name = "Element"]
        type ElementHandle;
        fn problem(self: &ElementHandle) -> &str;

        type FoundView;
        fn set_size(self: &mut FoundView, width: f32, height: f32);
        fn start(self: &mut FoundView, tag: i32, element: &ElementHandle);
        fn end(self: &mut FoundView);

        type Events;
        fn log(self: &Events, level: u32, message: String);
        fn error(self: &Events, error: JsError);
        fn transaction_ready(self: &Events, window: i32);
        fn frame_requested(self: &Events);
        fn finished(self: &Events);
        fn image_size_requested(
            self: &Events,
            source: ImageSource,
            promise: UniquePtr<ImageSizePromise>,
        );
        fn image_prefetch_requested(
            self: &Events,
            source: ImageSource,
            promise: UniquePtr<BooleanPromise>,
        );
        fn image_query_requested(
            self: &Events,
            uris: Vec<String>,
            promise: UniquePtr<ImageQueryPromise>,
        );
        fn color_scheme_chosen(self: &Events, is_chosen: bool, color_scheme: ColorScheme);
        fn announcement_requested(self: &Events, text: String, is_urgent: bool);
        fn reload_requested(self: &Events);
        fn errors_requested(self: &Events);
        fn add_shortcut(
            self: &Events,
            window: i32,
            id: i32,
            keys: String,
            options: ShortcutOptions,
        ) -> Result<()>;
        fn remove_shortcut(self: &Events, window: i32, id: i32);
        fn window_open_requested(
            self: &Events,
            window: i32,
            is_titled: bool,
            title: String,
            shape: WindowShape,
        );
        fn window_title_chosen(self: &Events, window: i32, is_chosen: bool, title: String);
        fn window_asks_before_closing(self: &Events, window: i32, asks: bool);
        fn window_asked(self: &Events, window: i32);
        fn window_close_requested(self: &Events, window: i32);
        fn window_minimize_requested(self: &Events, window: i32);
        fn window_maximize_requested(self: &Events, window: i32, is_maximized: bool);
        fn window_full_screen_requested(self: &Events, window: i32, is_full_screen: bool);
        fn window_title_bar_pressed(self: &Events, window: i32);
        fn window_menu_requested(self: &Events, window: i32);
        fn clipboard_write_requested(self: &Events, text: String);
        fn clipboard_share_requested(self: &Events, text: String);
        fn clipboard_read_requested(self: &Events, promise: UniquePtr<TextPromise>);
        fn link_open_requested(self: &Events, url: String, promise: UniquePtr<BooleanPromise>);
        fn link_check_requested(self: &Events, url: String, promise: UniquePtr<BooleanPromise>);

        type Blobs;
        fn add(self: &Blobs, data: Vec<u8>) -> String;
        fn join(self: &Blobs, id: String, parts: Vec<BlobPart>) -> Result<()>;
        fn memory(self: &Blobs, id: &str) -> usize;
        fn remove(self: &Blobs, id: &str);
        fn read_bytes(self: &Blobs, blob: &BlobSlice, promise: UniquePtr<BytesPromise>);
        fn read_text(
            self: &Blobs,
            blob: &BlobSlice,
            encoding: String,
            promise: UniquePtr<TextPromise>,
        );
        fn read_data_url(
            self: &Blobs,
            blob: &BlobSlice,
            kind: String,
            promise: UniquePtr<TextPromise>,
        );

        type Requests;
        fn send(
            self: &Requests,
            id: i32,
            request: HttpRequest,
            blobs: &Blobs,
            response: UniquePtr<NetworkResponse>,
        );
        fn cancel(self: &Requests, id: i32);
        fn clear_cookies(self: &Requests) -> bool;

        type DebuggerEvents;
        fn paused(self: &DebuggerEvents, is_paused: bool);
        fn reload_requested(self: &DebuggerEvents);

        type Sockets;
        fn connect(
            self: &Sockets,
            id: i32,
            url: String,
            protocols: Vec<String>,
            headers: Vec<HttpHeader>,
            listener: UniquePtr<SocketListener>,
        );
        fn send_text(self: &Sockets, id: i32, text: String);
        fn send_base64(self: &Sockets, id: i32, data: &str) -> Result<()>;
        fn send_blob(self: &Sockets, id: i32, blobs: &Blobs, blob: &BlobSlice) -> Result<()>;
        fn ping(self: &Sockets, id: i32);
        fn close(self: &Sockets, id: i32, code: u16, reason: String);
        fn encode_base64(data: &[u8]) -> String;

        type Transaction;
        fn create(self: &mut Transaction, tag: i32);
        fn set_modal(self: &mut Transaction, tag: i32, animation: ModalAnimation);
        fn set_element(self: &mut Transaction, tag: i32, element: &ElementHandle);
        fn delete_view(self: &mut Transaction, tag: i32);
        fn insert(self: &mut Transaction, tag: i32, parent: i32, index: i32, view: ViewData);
        fn remove(self: &mut Transaction, tag: i32, parent: i32, index: i32);
        fn update(self: &mut Transaction, tag: i32, view: ViewData);
        fn scroll_to(self: &mut Transaction, tag: i32, offset: Offset, animated: bool);
        fn scroll_to_end(self: &mut Transaction, tag: i32, animated: bool);
        fn flash_scrollbars(self: &mut Transaction, tag: i32);
        fn focus(self: &mut Transaction, tag: i32);
        fn blur(self: &mut Transaction, tag: i32);
        fn point_to(self: &mut Transaction, tag: i32);
        fn set_text(
            self: &mut Transaction,
            tag: i32,
            area: Frame,
            layout: &LayoutHandle,
            selectable: bool,
            selection_color: u32,
            cursors: Vec<TextCursor>,
        );
        fn set_accessibility(self: &mut Transaction, tag: i32, accessibility: Accessibility);
        fn set_links(self: &mut Transaction, tag: i32, links: Vec<TextLink>);
        fn set_image(self: &mut Transaction, tag: i32, image: Image);
        fn set_text_input(self: &mut Transaction, tag: i32, input: TextInput);
        fn edit_text(
            self: &mut Transaction,
            tag: i32,
            event_count: i32,
            has_text: bool,
            text: String,
            start: i32,
            end: i32,
        );

        type TextContext;
        fn layout(
            self: &TextContext,
            runs: &[TextRun],
            paragraph: TextParagraph,
            bounds: TextBounds,
        ) -> Box<LayoutHandle>;

        #[cxx_name = "TextLayout"]
        type LayoutHandle;
        fn width(self: &LayoutHandle) -> f32;
        fn height(self: &LayoutHandle) -> f32;
        fn lines(self: &LayoutHandle) -> Vec<TextLine>;
        /// The views that weren't cut.
        fn views(self: &LayoutHandle) -> Vec<TextView>;
        /// The index of the run whose letters are at a point, or -1.
        fn run_at(self: &LayoutHandle, x: f32, y: f32) -> isize;

        /// Splits a new text like the runs of the old one were. The first gets what's
        /// added at the start, and others what's added after them.
        fn change_runs(runs: &[String], text: &str) -> Vec<String>;
    }

    unsafe extern "C++" {
        include!("debugger.h");
        type Debugger;
        fn new_debugger(
            events: Box<DebuggerEvents>,
            sockets: Box<Sockets>,
            url: &str,
            app_id: &str,
            app_name: &str,
        ) -> SharedPtr<Debugger>;
        fn resume(&self);
    }

    extern "Rust" {
        type Script;
        fn bytes(self: &Script) -> &[u8];
    }

    unsafe extern "C++" {
        include!("instance.h");
        type Instance;
        fn new_instance(
            events: Box<Events>,
            requests: Box<Requests>,
            sockets: Box<Sockets>,
            blobs: Box<Blobs>,
            text_context: Box<TextContext>,
            metrics: &WindowMetrics,
            preferences: &Preferences,
            modules: Box<AppModules>,
            components: Box<AppComponents>,
            debugger: SharedPtr<Debugger>,
        ) -> UniquePtr<Instance>;
        fn load_script(&self, script: Box<Script>, url: &str);
        fn start_app(&self, name: &str);
        fn start_errors(&self);
        fn start_fast_refresh(&self, path: &str, host: &str, port: u16);
        fn open_window(&self, window: i32, metrics: &WindowMetrics);
        fn close_window(&self, window: i32);
        fn resize(&self, window: i32, metrics: &WindowMetrics);
        fn set_visible(&self, is_visible: bool);
        fn finish(&self);
        fn set_focused(&self, is_focused: bool);
        fn set_preferences(&self, preferences: &Preferences);
        fn set_assisted(&self, is_assisted: bool);
        fn set_window_state(&self, window: i32, state: &WindowState);
        fn take_transaction(&self, window: i32, transaction: &mut Transaction);
        fn reading_order(&self, window: i32) -> Vec<i32>;
        fn touch(&self, touch: &Touch);
        fn pointer(&self, event: &PointerEvent);
        fn scroll_blocker(&self) -> i32;
        fn focus_changed(&self, tag: i32, is_focused: bool);
        fn copy_rows(&self, list: i32, rows: &SelectedRows, is_shared: bool);
        fn rows_unmounted(&self, list: i32, ids: &[String]);
        fn press(&self, tag: i32);
        fn request_close(&self, tag: i32);
        fn activate(&self, tag: i32);
        fn accessibility_action(&self, tag: i32, name: &str);
        fn key(&self, tag: i32, key: &KeyPress);
        fn shortcut(&self, id: i32);
        fn window_focused(&self, window: i32);
        fn ask_to_close(&self, window: i32);
        fn text_input(&self, tag: i32, event: &TextInputEvent);
        fn pasted(&self, tag: i32, paste: &Paste);
        fn drag(&self, event: &DragEvent);
        fn scrolled(&self, tag: i32, offset: Offset);
        fn scroll_phase(&self, tag: i32, phase: ScrollPhase, offset: Offset);
        fn scroll_let_go(&self, tag: i32, offset: Offset, velocity: Offset, target: Offset);
        fn pulled(&self, tag: i32, distance: f32, is_over: bool);
        fn image_loading(&self, tag: i32);
        fn image_progressed(&self, tag: i32, loaded: u64, total: u64);
        fn image_loaded(&self, tag: i32, uri: &str, width: u32, height: u32);
        fn image_failed(&self, tag: i32, reason: &str, status: u16);
        fn start_frame(&self);
        fn run_animations(&self);
    }

    unsafe extern "C++" {
        include!("promises.h");
        type ImageSizePromise;
        fn resolve(self: Pin<&mut ImageSizePromise>, width: u32, height: u32);
        fn reject(self: Pin<&mut ImageSizePromise>, reason: &str);

        type BooleanPromise;
        fn resolve(self: Pin<&mut BooleanPromise>, value: bool);
        fn reject(self: Pin<&mut BooleanPromise>, reason: &str);

        type TextPromise;
        fn resolve(self: Pin<&mut TextPromise>, text: &str);
        fn reject(self: Pin<&mut TextPromise>, reason: &str);

        type BytesPromise;
        fn resolve(self: Pin<&mut BytesPromise>, bytes: Vec<u8>);
        fn reject(self: Pin<&mut BytesPromise>, reason: &str);

        type ImageQueryPromise;
        fn resolve(self: Pin<&mut ImageQueryPromise>, images: Vec<CachedImage>);

        type EventListeners;
        fn send(self: &EventListeners, value: Vec<Token>);

        type ValuePromise;
        fn resolve(self: Pin<&mut ValuePromise>, value: Vec<Token>);
        fn reject(self: Pin<&mut ValuePromise>, reason: &str);
    }

    unsafe extern "C++" {
        include!("elements.h");

        type Elements;
        fn find(self: &Elements, tag: i32, found: &mut FoundView);
    }

    unsafe extern "C++" {
        include!("socket_listener.h");
        type SocketListener;
        fn opened(self: Pin<&mut SocketListener>, protocol: String);
        fn received_text(self: Pin<&mut SocketListener>, text: String);
        fn received_data(self: Pin<&mut SocketListener>, data: Vec<u8>);
        fn closed(self: Pin<&mut SocketListener>, code: u16, reason: String);
        fn failed(self: Pin<&mut SocketListener>, reason: String);
    }

    unsafe extern "C++" {
        include!("network_response.h");
        type NetworkResponse;
        fn sent(self: Pin<&mut NetworkResponse>, sent: f64, total: f64);
        fn started(
            self: Pin<&mut NetworkResponse>,
            status: u16,
            url: String,
            headers: Vec<HttpHeader>,
        );
        fn received(self: Pin<&mut NetworkResponse>, data: String);
        fn received_blob(self: Pin<&mut NetworkResponse>, data: Vec<u8>, kind: String);
        fn received_part(self: Pin<&mut NetworkResponse>, text: String, loaded: f64, total: f64);
        fn progressed(self: Pin<&mut NetworkResponse>, loaded: f64, total: f64);
        fn completed(self: Pin<&mut NetworkResponse>);
        fn failed(self: Pin<&mut NetworkResponse>, reason: String, timed_out: bool);
    }
}
