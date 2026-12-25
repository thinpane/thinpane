//! React Native's C++ runtime, driven from Rust.

mod blobs;
mod form;
mod requests;
mod sockets;
mod text;

use std::{ops::Range, sync::Arc};

use ::text::{FontFile, TextLayout};
use cxx::UniquePtr;
use network::Client;
use url::Url;

use requests::Requests;
use sockets::{Sockets, encode_base64};
use text::{LayoutHandle, change_runs};

pub use blobs::Blobs;
pub use ffi::{
    Accessibility, AccessibilityAction, Background, BlendMode, BorderStyle, BoxShadow, CacheMode,
    CachedImage, ColorScheme, ColorStop, CornerRadii, CornerRadius, Cursor, DragPhase, EdgeColors,
    Edges, Filter, FilterKind, Frame, Gradient, GradientDirection, HttpHeader, Image, ImageSource,
    JsError, KeyPress, Length, LiveRegion, ModalAnimation, Modifiers, MouseAction, MouseEvent,
    Offset, OptionalNumber, Outline, PointerEvents, Preferences, RadialSize, Repeat, ResizeMode,
    Scrolling, StackFrame, SubmitBehavior, TextInput, TextInputEvent, TextInputEventKind, TextLink,
    TextParagraph, TextRun, Toggle, Touch, TouchPhase, Transform, ViewData, WindowMetrics,
};
pub use text::TextContext;

#[cxx::bridge(namespace = "host")]
mod ffi {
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

    /// A window's size in logical pixels, how many physical pixels each is, and how much
    /// larger than usual the user wants text.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct WindowMetrics {
        width: f32,
        height: f32,
        scale: f32,
        font_scale: f32,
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
        scrolling: Scrolling,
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
        /// Whether the user can scroll it.
        enabled: bool,
        /// From which item on what's visible stays in place when items before it
        /// change. Negative if nothing does.
        keeps_from: i32,
        /// How close to the start it follows new items there instead.
        follows_within: f32,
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

    /// When the user moves the content of a `ScrollView` directly.
    #[derive(Debug, Clone, Copy)]
    enum DragPhase {
        Start,
        End,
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

    /// A press of the pointer. Positions are in logical pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Touch {
        phase: TouchPhase,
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

    /// What the mouse does, for pointer events. Unlike touches, they're about any
    /// button and none, and go to the view under the mouse.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct MouseEvent {
        action: MouseAction,
        /// Zero if there's no view under the mouse.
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
    enum MouseAction {
        /// Includes buttons that change while others are held.
        Move,
        Down,
        Up,
        /// The main button went down and up on the same view.
        Click,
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
        Start,
        End,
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
    }

    extern "Rust" {
        type Events;
        fn log(self: &Events, level: u32, message: String);
        fn error(self: &Events, error: JsError);
        fn transaction_ready(self: &Events);
        fn frame_requested(self: &Events);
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
        fn add_shortcut(self: &Events, id: i32, keys: String) -> Result<()>;
        fn remove_shortcut(self: &Events, id: i32);
        fn clipboard_write_requested(self: &Events, text: String);
        fn clipboard_read_requested(self: &Events, promise: UniquePtr<TextPromise>);
        fn link_open_requested(self: &Events, url: String, promise: UniquePtr<BooleanPromise>);
        fn link_check_requested(self: &Events, url: String, promise: UniquePtr<BooleanPromise>);

        type Blobs;
        fn add(self: &Blobs, data: Vec<u8>) -> String;
        fn join(self: &Blobs, id: String, parts: Vec<BlobPart>) -> Result<()>;
        fn size(self: &Blobs, id: &str) -> usize;
        fn remove(self: &Blobs, id: &str);
        fn read_text(self: &Blobs, blob: &BlobSlice, encoding: &str) -> Result<String>;
        fn read_data_url(self: &Blobs, blob: &BlobSlice, kind: &str) -> Result<String>;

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
        fn delete_view(self: &mut Transaction, tag: i32);
        fn insert(self: &mut Transaction, tag: i32, parent: i32, index: i32, view: ViewData);
        fn remove(self: &mut Transaction, tag: i32, parent: i32, index: i32);
        fn update(self: &mut Transaction, tag: i32, view: ViewData);
        fn scroll_to(self: &mut Transaction, tag: i32, offset: Offset);
        fn scroll_to_end(self: &mut Transaction, tag: i32);
        fn focus(self: &mut Transaction, tag: i32);
        fn blur(self: &mut Transaction, tag: i32);
        fn point_to(self: &mut Transaction, tag: i32);
        fn set_text(
            self: &mut Transaction,
            tag: i32,
            x: f32,
            y: f32,
            layout: &LayoutHandle,
            selectable: bool,
            selection_color: u32,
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
        ) -> UniquePtr<Instance>;
        fn load_script(&self, source: &[u8], url: &str);
        fn start_app(&self, name: &str);
        fn start_fast_refresh(&self, path: &str, host: &str, port: u16);
        fn resize(&self, metrics: &WindowMetrics);
        fn set_visible(&self, is_visible: bool);
        fn set_focused(&self, is_focused: bool);
        fn set_preferences(&self, preferences: &Preferences);
        fn set_assisted(&self, is_assisted: bool);
        fn take_transaction(&self, transaction: &mut Transaction);
        fn touch(&self, touch: &Touch);
        fn mouse(&self, event: &MouseEvent);
        fn focus_changed(&self, tag: i32, is_focused: bool);
        fn press(&self, tag: i32);
        fn request_close(&self, tag: i32);
        fn activate(&self, tag: i32);
        fn accessibility_action(&self, tag: i32, name: &str);
        fn key(&self, tag: i32, key: &KeyPress);
        fn shortcut(&self, id: i32);
        fn text_input(&self, tag: i32, event: &TextInputEvent);
        fn scrolled(&self, tag: i32, offset: Offset);
        fn dragged(&self, tag: i32, phase: DragPhase, offset: Offset);
        fn image_loading(&self, tag: i32);
        fn image_progressed(&self, tag: i32, loaded: u64, total: u64);
        fn image_loaded(&self, tag: i32, width: u32, height: u32);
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

        type ImageQueryPromise;
        fn resolve(self: Pin<&mut ImageQueryPromise>, images: Vec<CachedImage>);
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

/// What the runtime reports back. Methods are called on the JavaScript thread,
/// except `transaction_ready` and `frame_requested`, which can be called on any.
pub trait Delegate: Send + Sync {
    fn log(&self, level: LogLevel, message: String);
    fn error(&self, error: JsError);
    /// The app changed: [`Runtime::take_transaction`] has something to return.
    fn transaction_ready(&self);
    /// JavaScript or an animation waits for a frame: [`Runtime::start_frame`] and
    /// [`Runtime::run_animations`] have to be called.
    fn frame_requested(&self);
    fn image_requested(&self, request: ImageRequest);
    /// The app wants to look light or dark, or like the system again.
    fn color_scheme_chosen(&self, color_scheme: Option<ColorScheme>);
    fn clipboard_requested(&self, request: ClipboardRequest);
    fn link_requested(&self, request: LinkRequest);
    /// The app wants screen readers to say something, and to stop what they're saying for it
    /// if it's urgent.
    fn announcement_requested(&self, text: String, is_urgent: bool);
    /// The app wants to start again. It only does in development mode.
    fn reload_requested(&self);
    /// The app wants to hear of some keys, like `Mod+K`, with [`Runtime::shortcut`].
    /// Fails if they don't make sense. A greater `id` is newer.
    fn add_shortcut(&self, id: i32, keys: &str) -> Result<(), String>;
    fn remove_shortcut(&self, id: i32);
}

/// What JavaScript wants of an image besides showing it.
pub enum ImageRequest {
    /// How large it is.
    Size(ImageSource, ImageSizePromise),
    /// To have it on disk already when it's shown.
    Prefetch(ImageSource, BooleanPromise),
    /// Which of these are in memory or on disk.
    Query(Vec<String>, ImageQueryPromise),
}

/// What JavaScript wants done with the clipboard.
pub enum ClipboardRequest {
    Write(String),
    /// What's read is empty if there's no text.
    Read(TextPromise),
}

/// What JavaScript wants done with an address.
pub enum LinkRequest {
    /// Opens it in the user's browser, or the app for its kind.
    Open(String, BooleanPromise),
    /// Whether there is one.
    Check(String, BooleanPromise),
}

/// JavaScript waits for the size of an image.
pub struct ImageSizePromise(UniquePtr<ffi::ImageSizePromise>);

// SAFETY: it passes the size on to JavaScript's thread.
unsafe impl Send for ImageSizePromise {}

impl ImageSizePromise {
    /// Tells JavaScript the width and height in pixels, or why there are none. It
    /// can be called on any thread.
    pub fn settle(mut self, size: Result<(u32, u32), String>) {
        match size {
            Ok((width, height)) => self.0.pin_mut().resolve(width, height),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits to know whether something is so, or was done.
pub struct BooleanPromise(UniquePtr<ffi::BooleanPromise>);

// SAFETY: it passes the result on to JavaScript's thread.
unsafe impl Send for BooleanPromise {}

impl BooleanPromise {
    /// Tells JavaScript the answer, or why there's none. It can be called on any
    /// thread.
    pub fn settle(mut self, answer: Result<bool, String>) {
        match answer {
            Ok(answer) => self.0.pin_mut().resolve(answer),
            Err(reason) => self.0.pin_mut().reject(&reason),
        }
    }
}

/// JavaScript waits for a text.
pub struct TextPromise(UniquePtr<ffi::TextPromise>);

// SAFETY: it passes the text on to JavaScript's thread.
unsafe impl Send for TextPromise {}

impl TextPromise {
    /// It can be called on any thread.
    pub fn resolve(mut self, text: &str) {
        self.0.pin_mut().resolve(text);
    }
}

/// JavaScript waits to know where images are.
pub struct ImageQueryPromise(UniquePtr<ffi::ImageQueryPromise>);

// SAFETY: it passes the images on to JavaScript's thread.
unsafe impl Send for ImageQueryPromise {}

impl ImageQueryPromise {
    /// It can be called on any thread.
    pub fn resolve(mut self, images: Vec<CachedImage>) {
        self.0.pin_mut().resolve(images);
    }
}

/// The tag of the view that contains the app. It always exists.
pub const ROOT_TAG: i32 = 1;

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
        /// Where the text starts, relative to the view.
        x: f32,
        y: f32,
        layout: Arc<TextLayout>,
        selectable: bool,
        /// Behind what's selected. 0 if the app doesn't choose.
        selection_color: u32,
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
    },
    /// Scrolls to the right end if it's horizontal, and otherwise to the bottom.
    ScrollToEnd {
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

struct Transaction {
    operations: Vec<MountOperation>,
    text: TextContext,
}

impl Transaction {
    fn create(&mut self, tag: i32) {
        self.operations.push(MountOperation::Create { tag });
    }

    fn set_modal(&mut self, tag: i32, animation: ModalAnimation) {
        self.operations
            .push(MountOperation::SetModal { tag, animation });
    }

    fn delete_view(&mut self, tag: i32) {
        self.operations.push(MountOperation::Delete { tag });
    }

    fn insert(&mut self, tag: i32, parent: i32, index: i32, view: ViewData) {
        self.operations.push(MountOperation::Insert {
            tag,
            parent,
            index: child_index(index),
            view,
        });
    }

    fn remove(&mut self, tag: i32, parent: i32, index: i32) {
        self.operations.push(MountOperation::Remove {
            tag,
            parent,
            index: child_index(index),
        });
    }

    fn update(&mut self, tag: i32, view: ViewData) {
        self.operations.push(MountOperation::Update { tag, view });
    }

    fn scroll_to(&mut self, tag: i32, offset: Offset) {
        self.operations
            .push(MountOperation::ScrollTo { tag, offset });
    }

    fn scroll_to_end(&mut self, tag: i32) {
        self.operations.push(MountOperation::ScrollToEnd { tag });
    }

    fn focus(&mut self, tag: i32) {
        self.operations.push(MountOperation::Focus { tag });
    }

    fn blur(&mut self, tag: i32) {
        self.operations.push(MountOperation::Blur { tag });
    }

    fn point_to(&mut self, tag: i32) {
        self.operations.push(MountOperation::PointTo { tag });
    }

    fn set_text(
        &mut self,
        tag: i32,
        x: f32,
        y: f32,
        layout: &LayoutHandle,
        selectable: bool,
        selection_color: u32,
    ) {
        self.operations.push(MountOperation::SetText {
            tag,
            x,
            y,
            layout: layout.0.clone(),
            selectable,
            selection_color,
        });
    }

    fn set_accessibility(&mut self, tag: i32, accessibility: Accessibility) {
        let is_plain = accessibility == Accessibility::default();
        self.operations.push(MountOperation::SetAccessibility {
            tag,
            accessibility: (!is_plain).then(|| Box::new(accessibility)),
        });
    }

    fn set_links(&mut self, tag: i32, links: Vec<TextLink>) {
        self.operations
            .push(MountOperation::SetLinks { tag, links });
    }

    fn set_image(&mut self, tag: i32, image: Image) {
        self.operations
            .push(MountOperation::SetImage { tag, image });
    }

    fn set_text_input(&mut self, tag: i32, input: TextInput) {
        self.operations.push(MountOperation::SetTextInput {
            tag,
            input: Box::new(input),
            context: self.text.clone(),
        });
    }

    fn edit_text(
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Info,
    Warning,
    Error,
}

struct Events(Box<dyn Delegate>);

impl Events {
    fn log(&self, level: u32, message: String) {
        let level = match level {
            0 => LogLevel::Trace,
            1 => LogLevel::Info,
            2 => LogLevel::Warning,
            _ => LogLevel::Error,
        };
        self.0.log(level, message);
    }

    fn error(&self, error: JsError) {
        self.0.error(error);
    }

    fn transaction_ready(&self) {
        self.0.transaction_ready();
    }

    fn frame_requested(&self) {
        self.0.frame_requested();
    }

    fn image_size_requested(&self, source: ImageSource, promise: UniquePtr<ffi::ImageSizePromise>) {
        let request = ImageRequest::Size(source, ImageSizePromise(promise));
        self.0.image_requested(request);
    }

    fn image_prefetch_requested(
        &self,
        source: ImageSource,
        promise: UniquePtr<ffi::BooleanPromise>,
    ) {
        let request = ImageRequest::Prefetch(source, BooleanPromise(promise));
        self.0.image_requested(request);
    }

    fn image_query_requested(&self, uris: Vec<String>, promise: UniquePtr<ffi::ImageQueryPromise>) {
        let request = ImageRequest::Query(uris, ImageQueryPromise(promise));
        self.0.image_requested(request);
    }

    fn color_scheme_chosen(&self, is_chosen: bool, color_scheme: ColorScheme) {
        self.0
            .color_scheme_chosen(is_chosen.then_some(color_scheme));
    }

    fn announcement_requested(&self, text: String, is_urgent: bool) {
        self.0.announcement_requested(text, is_urgent);
    }

    fn reload_requested(&self) {
        self.0.reload_requested();
    }

    fn add_shortcut(&self, id: i32, keys: String) -> Result<(), String> {
        self.0.add_shortcut(id, &keys)
    }

    fn remove_shortcut(&self, id: i32) {
        self.0.remove_shortcut(id);
    }

    fn clipboard_write_requested(&self, text: String) {
        self.0.clipboard_requested(ClipboardRequest::Write(text));
    }

    fn clipboard_read_requested(&self, promise: UniquePtr<ffi::TextPromise>) {
        let request = ClipboardRequest::Read(TextPromise(promise));
        self.0.clipboard_requested(request);
    }

    fn link_open_requested(&self, url: String, promise: UniquePtr<ffi::BooleanPromise>) {
        let request = LinkRequest::Open(url, BooleanPromise(promise));
        self.0.link_requested(request);
    }

    fn link_check_requested(&self, url: String, promise: UniquePtr<ffi::BooleanPromise>) {
        let request = LinkRequest::Check(url, BooleanPromise(promise));
        self.0.link_requested(request);
    }
}

/// A JavaScript runtime on its own thread. Dropping it stops the thread.
pub struct Runtime {
    instance: UniquePtr<ffi::Instance>,
    blobs: Blobs,
    text: TextContext,
}

impl Runtime {
    /// Its requests share the client's connections and cookies. Text can use the
    /// fonts, besides the system's.
    pub fn new(
        delegate: impl Delegate + 'static,
        client: Arc<Client>,
        fonts: &[FontFile],
        metrics: WindowMetrics,
        preferences: Preferences,
    ) -> Self {
        let blobs = Blobs::default();
        let text = TextContext::new(fonts);
        let instance = ffi::new_instance(
            Box::new(Events(Box::new(delegate))),
            Box::new(Requests::new(client.clone())),
            Box::new(Sockets::new(client)),
            Box::new(blobs.clone()),
            Box::new(text.clone()),
            &metrics,
            &preferences,
        );
        Self {
            instance,
            blobs,
            text,
        }
    }

    /// The data of the app's blobs.
    pub fn blobs(&self) -> &Blobs {
        &self.blobs
    }

    /// Lays out text with the app's fonts too.
    pub fn text(&self) -> &TextContext {
        &self.text
    }

    /// Evaluates a script on the JavaScript thread, without waiting for it. The
    /// app's images are looked for next to its URL.
    pub fn load_script(&self, source: &[u8], url: &str) {
        self.instance.load_script(source, url);
    }

    /// Shows the app registered under this name with `AppRegistry`, once the
    /// script has run.
    pub fn start_app(&self, name: &str) {
        self.instance.start_app(name);
    }

    /// Updates the app when its files change, as long as it runs. The script has to be
    /// from Metro, which has it at this URL.
    pub fn start_fast_refresh(&self, url: &Url) {
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default().unwrap_or_default();
        self.instance.start_fast_refresh(url.path(), host, port);
    }

    pub fn resize(&self, metrics: WindowMetrics) {
        self.instance.resize(&metrics);
    }

    /// Tells the app whether its window can be seen, at least in part.
    pub fn set_visible(&self, is_visible: bool) {
        self.instance.set_visible(is_visible);
    }

    /// Tells the app that its window got or lost the keyboard.
    pub fn set_focused(&self, is_focused: bool) {
        self.instance.set_focused(is_focused);
    }

    /// Has to be called when the user changes them. Telling it the same again does nothing.
    pub fn set_preferences(&self, preferences: Preferences) {
        self.instance.set_preferences(&preferences);
    }

    /// Whether there are assistive tools, like screen readers. There are none at first.
    pub fn set_assisted(&self, is_assisted: bool) {
        self.instance.set_assisted(is_assisted);
    }

    /// Takes what changed in the tree of views since the last call, to apply all
    /// at once and in order.
    pub fn take_transaction(&self) -> Vec<MountOperation> {
        let mut transaction = Transaction {
            operations: Vec::new(),
            text: self.text.clone(),
        };
        self.instance.take_transaction(&mut transaction);
        transaction.operations
    }

    /// Tells the app what the user did in a `TextInput`.
    pub fn text_input(&self, tag: i32, event: &TextInputEvent) {
        self.instance.text_input(tag, event);
    }

    /// Tells the app about a touch. There can be one at a time, and only views
    /// from transactions already taken can be touched.
    pub fn touch(&self, touch: Touch) {
        self.instance.touch(&touch);
    }

    /// Tells the app about the mouse. It learns from this what's hovered.
    pub fn mouse(&self, event: MouseEvent) {
        self.instance.mouse(&event);
    }

    /// Tells the app that a view got the focus or lost it.
    pub fn focus_changed(&self, tag: i32, is_focused: bool) {
        self.instance.focus_changed(tag, is_focused);
    }

    /// Presses a view without touching it, as with a key.
    pub fn press(&self, tag: i32) {
        self.instance.press(tag);
    }

    /// Tells the app that the user wants to close a modal.
    pub fn request_close(&self, tag: i32) {
        self.instance.request_close(tag);
    }

    /// Presses a view or a link in a `Text` for an assistive tool.
    pub fn activate(&self, tag: i32) {
        self.instance.activate(tag);
    }

    /// Does one of a view's [`Accessibility::actions`].
    pub fn accessibility_action(&self, tag: i32, name: &str) {
        self.instance.accessibility_action(tag, name);
    }

    /// Tells the app about a key, for the view that has the focus.
    pub fn key(&self, tag: i32, key: &KeyPress) {
        self.instance.key(tag, key);
    }

    /// Tells the app that the keys of a shortcut were pressed.
    pub fn shortcut(&self, id: i32) {
        self.instance.shortcut(id);
    }

    /// Tells the app how far a `ScrollView` is scrolled. It needs to know where
    /// views are.
    pub fn scrolled(&self, tag: i32, offset: Offset) {
        self.instance.scrolled(tag, offset);
    }

    /// Tells the app that the user starts or stops dragging the content of a
    /// `ScrollView`.
    pub fn dragged(&self, tag: i32, phase: DragPhase, offset: Offset) {
        self.instance.dragged(tag, phase, offset);
    }

    /// Tells the app that an `Image` starts to load.
    pub fn image_loading(&self, tag: i32) {
        self.instance.image_loading(tag);
    }

    /// Tells the app how many bytes of an `Image` were downloaded.
    pub fn image_progressed(&self, tag: i32, loaded: u64, total: u64) {
        self.instance.image_progressed(tag, loaded, total);
    }

    /// Tells the app that an `Image` was loaded, and the size of its file in pixels.
    pub fn image_loaded(&self, tag: i32, (width, height): (u32, u32)) {
        self.instance.image_loaded(tag, width, height);
    }

    /// Tells the app why an `Image` can't be shown. `status` is what the server
    /// answered with, or zero if that isn't why.
    pub fn image_failed(&self, tag: i32, reason: &str, status: u16) {
        self.instance.image_failed(tag, reason, status);
    }

    /// Moves animations on to the current time, if there are any. What that
    /// changes, and what follows scrolling, is in the next transaction. It has to
    /// be called whenever a frame is drawn, on the thread that reports scrolling.
    pub fn run_animations(&self) {
        self.instance.run_animations();
    }

    /// Runs what JavaScript passed to `requestAnimationFrame`, if anything. It
    /// has to be called whenever a frame is drawn.
    pub fn start_frame(&self) {
        self.instance.start_frame();
    }
}
