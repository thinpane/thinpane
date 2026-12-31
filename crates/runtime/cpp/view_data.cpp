#include "view_data.h"

#include <algorithm>
#include <cmath>
#include <iterator>
#include <optional>
#include <variant>
#include <vector>

#include <react/renderer/components/FBReactNativeSpec/ShadowNodes.h>
#include <react/renderer/components/view/BaseViewProps.h>

#include "image_view.h"
#include "modal.h"
#include "runtime/src/bridge.rs.h"
#include "scroll_view.h"
#include "text_input.h"

namespace host {

namespace react = facebook::react;

namespace {

Cursor toCursor(react::Cursor cursor) {
  switch (cursor) {
    case react::Cursor::Auto:
      return Cursor::Auto;
    case react::Cursor::Alias:
      return Cursor::Alias;
    case react::Cursor::AllScroll:
      return Cursor::AllScroll;
    case react::Cursor::Cell:
      return Cursor::Cell;
    case react::Cursor::ColResize:
      return Cursor::ColResize;
    case react::Cursor::ContextMenu:
      return Cursor::ContextMenu;
    case react::Cursor::Copy:
      return Cursor::Copy;
    case react::Cursor::Crosshair:
      return Cursor::Crosshair;
    case react::Cursor::Default:
      return Cursor::Default;
    case react::Cursor::EResize:
      return Cursor::EResize;
    case react::Cursor::EWResize:
      return Cursor::EWResize;
    case react::Cursor::Grab:
      return Cursor::Grab;
    case react::Cursor::Grabbing:
      return Cursor::Grabbing;
    case react::Cursor::Help:
      return Cursor::Help;
    case react::Cursor::Move:
      return Cursor::Move;
    case react::Cursor::NEResize:
      return Cursor::NEResize;
    case react::Cursor::NESWResize:
      return Cursor::NESWResize;
    case react::Cursor::NResize:
      return Cursor::NResize;
    case react::Cursor::NSResize:
      return Cursor::NSResize;
    case react::Cursor::NWResize:
      return Cursor::NWResize;
    case react::Cursor::NWSEResize:
      return Cursor::NWSEResize;
    case react::Cursor::NoDrop:
      return Cursor::NoDrop;
    case react::Cursor::None:
      return Cursor::None;
    case react::Cursor::NotAllowed:
      return Cursor::NotAllowed;
    case react::Cursor::Pointer:
      return Cursor::Pointer;
    case react::Cursor::Progress:
      return Cursor::Progress;
    case react::Cursor::RowResize:
      return Cursor::RowResize;
    case react::Cursor::SResize:
      return Cursor::SResize;
    case react::Cursor::SEResize:
      return Cursor::SEResize;
    case react::Cursor::SWResize:
      return Cursor::SWResize;
    case react::Cursor::Text:
      return Cursor::Text;
    case react::Cursor::Url:
      return Cursor::Url;
    case react::Cursor::WResize:
      return Cursor::WResize;
    case react::Cursor::Wait:
      return Cursor::Wait;
    case react::Cursor::ZoomIn:
      return Cursor::ZoomIn;
    case react::Cursor::ZoomOut:
      return Cursor::ZoomOut;
  }
}

PointerEvents toPointerEvents(react::PointerEventsMode mode) {
  switch (mode) {
    case react::PointerEventsMode::Auto:
      return PointerEvents::Auto;
    case react::PointerEventsMode::None:
      return PointerEvents::None;
    case react::PointerEventsMode::BoxNone:
      return PointerEvents::BoxNone;
    case react::PointerEventsMode::BoxOnly:
      return PointerEvents::BoxOnly;
  }
}

BorderStyle toBorderStyle(react::BorderStyle style) {
  switch (style) {
    case react::BorderStyle::Solid:
      return BorderStyle::Solid;
    case react::BorderStyle::Dotted:
      return BorderStyle::Dotted;
    case react::BorderStyle::Dashed:
      return BorderStyle::Dashed;
  }
}

BorderStyle toBorderStyle(react::OutlineStyle style) {
  switch (style) {
    case react::OutlineStyle::Solid:
      return BorderStyle::Solid;
    case react::OutlineStyle::Dotted:
      return BorderStyle::Dotted;
    case react::OutlineStyle::Dashed:
      return BorderStyle::Dashed;
  }
}

BlendMode toBlendMode(react::BlendMode mode) {
  switch (mode) {
    case react::BlendMode::Normal:
      return BlendMode::Normal;
    case react::BlendMode::Multiply:
      return BlendMode::Multiply;
    case react::BlendMode::Screen:
      return BlendMode::Screen;
    case react::BlendMode::Overlay:
      return BlendMode::Overlay;
    case react::BlendMode::Darken:
      return BlendMode::Darken;
    case react::BlendMode::Lighten:
      return BlendMode::Lighten;
    case react::BlendMode::ColorDodge:
      return BlendMode::ColorDodge;
    case react::BlendMode::ColorBurn:
      return BlendMode::ColorBurn;
    case react::BlendMode::HardLight:
      return BlendMode::HardLight;
    case react::BlendMode::SoftLight:
      return BlendMode::SoftLight;
    case react::BlendMode::Difference:
      return BlendMode::Difference;
    case react::BlendMode::Exclusion:
      return BlendMode::Exclusion;
    case react::BlendMode::Hue:
      return BlendMode::Hue;
    case react::BlendMode::Saturation:
      return BlendMode::Saturation;
    case react::BlendMode::Color:
      return BlendMode::Color;
    case react::BlendMode::Luminosity:
      return BlendMode::Luminosity;
    case react::BlendMode::PlusLighter:
      return BlendMode::PlusLighter;
  }
}

Repeat toRepeat(react::BackgroundRepeatStyle style) {
  switch (style) {
    case react::BackgroundRepeatStyle::Repeat:
      return Repeat::Repeat;
    case react::BackgroundRepeatStyle::Space:
      return Repeat::Space;
    case react::BackgroundRepeatStyle::Round:
      return Repeat::Round;
    case react::BackgroundRepeatStyle::NoRepeat:
      return Repeat::NoRepeat;
  }
}

Length toLength(const react::ValueUnit& value) {
  return value.unit == react::UnitType::Percent ? Length{.points = 0, .fraction = value.value / 100}
                                                : Length{.points = value.value, .fraction = 0};
}

// A distance from the start or from the end. The end goes first, because React
// Native leaves the start of a background at zero when only the end is given.
Length toPosition(
    const std::optional<react::ValueUnit>& start,
    const std::optional<react::ValueUnit>& end,
    float defaultFraction) {
  if (end) {
    auto length = toLength(*end);
    return {.points = -length.points, .fraction = 1 - length.fraction};
  }
  if (start) {
    return toLength(*start);
  }
  return {.points = 0, .fraction = defaultFraction};
}

GradientDirection toDirection(react::GradientKeyword keyword) {
  switch (keyword) {
    case react::GradientKeyword::ToTopRight:
      return GradientDirection::TopRight;
    case react::GradientKeyword::ToBottomRight:
      return GradientDirection::BottomRight;
    case react::GradientKeyword::ToTopLeft:
      return GradientDirection::TopLeft;
    case react::GradientKeyword::ToBottomLeft:
      return GradientDirection::BottomLeft;
  }
}

RadialSize toRadialSize(react::RadialGradientSize::SizeKeyword keyword) {
  switch (keyword) {
    case react::RadialGradientSize::SizeKeyword::ClosestSide:
      return RadialSize::ClosestSide;
    case react::RadialGradientSize::SizeKeyword::FarthestSide:
      return RadialSize::FarthestSide;
    case react::RadialGradientSize::SizeKeyword::ClosestCorner:
      return RadialSize::ClosestCorner;
    case react::RadialGradientSize::SizeKeyword::FarthestCorner:
      return RadialSize::FarthestCorner;
  }
}

Gradient toGradient(const react::BackgroundImage& image) {
  Gradient gradient{};
  const std::vector<react::ColorStop>* stops = nullptr;
  if (const auto* linear = std::get_if<react::LinearGradient>(&image)) {
    stops = &linear->colorStops;
    if (const auto* angle = std::get_if<react::Float>(&linear->direction)) {
      gradient.direction = GradientDirection::Angle;
      gradient.angle = *angle;
    } else {
      gradient.direction = toDirection(std::get<react::GradientKeyword>(linear->direction));
    }
  } else {
    const auto& radial = std::get<react::RadialGradient>(image);
    stops = &radial.colorStops;
    gradient.direction = radial.shape == react::RadialGradientShape::Circle
        ? GradientDirection::Circle
        : GradientDirection::Ellipse;
    gradient.center_x = toPosition(radial.position.left, radial.position.right, 0.5);
    gradient.center_y = toPosition(radial.position.top, radial.position.bottom, 0.5);
    if (const auto* keyword =
            std::get_if<react::RadialGradientSize::SizeKeyword>(&radial.size.value)) {
      gradient.radial_size = toRadialSize(*keyword);
    } else {
      const auto& radii = std::get<react::RadialGradientSize::Dimensions>(radial.size.value);
      gradient.radial_size = RadialSize::Radii;
      gradient.radius_x = toLength(radii.x);
      gradient.radius_y = toLength(radii.y);
    }
  }
  for (const auto& stop : *stops) {
    gradient.stops.push_back(ColorStop{
        .color = static_cast<uint32_t>(*stop.color),
        .is_hint = !stop.color,
        .has_position = stop.position.unit != react::UnitType::Undefined,
        .position = toLength(stop.position),
    });
  }
  return gradient;
}

// The lists of sizes, positions and repeats start again when they're shorter than
// the list of images.
rust::Vec<Background> toBackgrounds(const react::BaseViewProps& props) {
  auto at = []<typename T>(const std::vector<T>& values, size_t index) {
    return values.empty() ? T{} : values[index % values.size()];
  };
  // Gradients have no size of their own, so the rest is as large as the view.
  auto toSize = [](const std::variant<std::monostate, react::ValueUnit>& size) {
    const auto* length = std::get_if<react::ValueUnit>(&size);
    return length ? toLength(*length) : Length{.points = 0, .fraction = 1};
  };
  rust::Vec<Background> backgrounds;
  for (size_t index = 0; index < props.backgroundImage.size(); index++) {
    const auto size = at(props.backgroundSize, index);
    const auto* lengths = std::get_if<react::BackgroundSizeLengthPercentage>(&size);
    const auto position = at(props.backgroundPosition, index);
    const auto repeat = at(props.backgroundRepeat, index);
    backgrounds.push_back(Background{
        .gradient = toGradient(props.backgroundImage[index]),
        .width = toSize(lengths ? lengths->x : std::monostate{}),
        .height = toSize(lengths ? lengths->y : std::monostate{}),
        .x = toPosition(position.left, position.right, 0),
        .y = toPosition(position.top, position.bottom, 0),
        .repeat_x = toRepeat(repeat.x),
        .repeat_y = toRepeat(repeat.y),
    });
  }
  return backgrounds;
}

// Whether a view that was turned in 3D shows its back: its front no longer points
// towards us. Mirroring a view isn't turning it.
bool facesAway(const react::Transform& transform) {
  const auto& m = transform.matrix;
  const auto front = m[0] * m[5] - m[1] * m[4];
  const auto determinant = m[10] * front + m[6] * (m[1] * m[8] - m[0] * m[9]) +
      m[2] * (m[4] * m[9] - m[5] * m[8]);
  return front * determinant < 0;
}

Scrolling toScrolling(const react::ShadowView& view) {
  Scrolling scrolling{
      .is_mirrored = isMirrored(view.layoutMetrics),
      .enabled = false,
      .keeps_from = -1,
      .follows_within = -1,
      // Fields can also scroll.
      .deceleration_rate = react::BaseScrollViewProps::kDefaultDecelerationRate,
  };
  if (!isScrollView(view)) {
    return scrolling;
  }
  const auto range = scrollRange(view);
  scrolling.range = {.x = range.x, .y = range.y};
  const auto& props = scrollViewProps(view);
  scrolling.horizontal = props.horizontal;
  scrolling.enabled = props.scrollEnabled;
  scrolling.has_horizontal_bar = props.showsHorizontalScrollIndicator;
  scrolling.has_vertical_bar = props.showsVerticalScrollIndicator;
  scrolling.keeps_bars = props.persistentScrollbar;
  scrolling.deceleration_rate = props.decelerationRate;
  scrolling.has_white_bars = props.indicatorStyle == react::ScrollViewIndicatorStyle::White;
  if (const auto& position = props.maintainVisibleContentPosition) {
    scrolling.keeps_from = position->minIndexForVisible;
    scrolling.follows_within = position->autoscrollToTopThreshold.value_or(-1);
  }
  return scrolling;
}

Snapping toSnapping(const react::ShadowView& view) {
  Snapping snapping{};
  if (!isScrollView(view)) {
    return snapping;
  }
  const auto& props = scrollViewProps(view);
  const auto shown = view.layoutMetrics.getPaddingFrame().size;
  const auto length = props.horizontal ? shown.width : shown.height;
  snapping.one_at_a_time = props.disableIntervalMomentum;
  if (!props.snapToOffsets.empty()) {
    std::ranges::copy(props.snapToOffsets, std::back_inserter(snapping.offsets));
    snapping.is_free_before = !props.snapToStart;
    snapping.is_free_after = !props.snapToEnd;
  } else if (props.snapToInterval > 0) {
    snapping.interval = props.snapToInterval;
    using Alignment = react::ScrollViewSnapToAlignment;
    const auto alignment = props.snapToAlignment.value_or(Alignment::Start);
    if (alignment == Alignment::Center) {
      snapping.shift = (length - snapping.interval) / 2;
    } else if (alignment == Alignment::End) {
      snapping.shift = length;
    }
  } else if (props.pagingEnabled) {
    snapping.interval = length;
    snapping.one_at_a_time = true;
  }
  return snapping;
}

// Lines and shadows are black unless they're given a color.
uint32_t toDefaultBlack(const react::SharedColor& color) {
  return color ? static_cast<uint32_t>(*color) : 0xff000000;
}

FilterKind toFilterKind(react::FilterType type) {
  switch (type) {
    case react::FilterType::Blur:
      return FilterKind::Blur;
    case react::FilterType::Brightness:
      return FilterKind::Brightness;
    case react::FilterType::Contrast:
      return FilterKind::Contrast;
    case react::FilterType::DropShadow:
      return FilterKind::DropShadow;
    case react::FilterType::Grayscale:
      return FilterKind::Grayscale;
    case react::FilterType::HueRotate:
      return FilterKind::HueRotate;
    case react::FilterType::Invert:
      return FilterKind::Invert;
    case react::FilterType::Opacity:
      return FilterKind::Opacity;
    case react::FilterType::Saturate:
      return FilterKind::Saturate;
    case react::FilterType::Sepia:
      return FilterKind::Sepia;
  }
}

Filter toFilter(const react::FilterFunction& function) {
  Filter filter{.kind = toFilterKind(function.type)};
  if (const auto* shadow = std::get_if<react::DropShadowParams>(&function.parameters)) {
    filter.amount = shadow->standardDeviation;
    filter.offset = {.x = shadow->offsetX, .y = shadow->offsetY};
    filter.color = toDefaultBlack(shadow->color);
  } else {
    filter.amount = std::get<react::Float>(function.parameters);
  }
  return filter;
}

// The shadow of the `shadow*` styles. As on iOS, it's the box's if that has a solid
// background, and otherwise follows everything in the view.
void addShadow(
    const react::ViewProps& props,
    rust::Vec<BoxShadow>& shadows,
    rust::Vec<Filter>& filters) {
  if (props.shadowOpacity <= 0) {
    return;
  }
  const auto shadowColor = toDefaultBlack(props.shadowColor);
  const auto alpha = std::round((shadowColor >> 24) * std::min(props.shadowOpacity, 1.0f));
  const auto color = (static_cast<uint32_t>(alpha) << 24) | (shadowColor & 0xffffff);
  const auto& offset = props.shadowOffset;
  if (static_cast<uint32_t>(*props.backgroundColor) >> 24 == 0xff) {
    shadows.push_back(BoxShadow{
        .x = offset.width,
        .y = offset.height,
        // The radius is a standard deviation, which is half of what CSS calls blur.
        .blur = props.shadowRadius * 2,
        .spread = 0,
        .color = color,
        .inset = false,
    });
  } else {
    filters.push_back(Filter{
        .kind = FilterKind::DropShadow,
        .amount = props.shadowRadius,
        .offset = {.x = offset.width, .y = offset.height},
        .color = color,
    });
  }
}

ResizeMode toResizeMode(react::ImageResizeMode mode) {
  switch (mode) {
    case react::ImageResizeMode::Cover:
      return ResizeMode::Cover;
    case react::ImageResizeMode::Contain:
      return ResizeMode::Contain;
    case react::ImageResizeMode::Stretch:
      return ResizeMode::Stretch;
    case react::ImageResizeMode::Center:
      return ResizeMode::Center;
    case react::ImageResizeMode::Repeat:
      return ResizeMode::Repeat;
    case react::ImageResizeMode::None:
      return ResizeMode::None;
  }
}

CacheMode toCacheMode(react::ImageSource::CacheStategy mode) {
  switch (mode) {
    case react::ImageSource::CacheStategy::Default:
      return CacheMode::Default;
    case react::ImageSource::CacheStategy::Reload:
      return CacheMode::Reload;
    case react::ImageSource::CacheStategy::ForceCache:
      return CacheMode::ForceCache;
    case react::ImageSource::CacheStategy::OnlyIfCached:
      return CacheMode::OnlyIfCached;
  }
}

ImageSource toImageSource(const react::ImageSource& source) {
  ImageSource result{
      .uri = rust::String::lossy(source.uri),
      .method = rust::String::lossy(source.method),
      .headers = {},
      .body = rust::String::lossy(source.body),
      .cache = toCacheMode(source.cache),
  };
  // React Native has them in any order, and it can differ for the same ones.
  auto headers = source.headers;
  std::sort(headers.begin(), headers.end());
  for (const auto& [name, value] : headers) {
    result.headers.push_back(
        HttpHeader{.name = rust::String::lossy(name), .value = rust::String::lossy(value)});
  }
  return result;
}

SelectionRole toSelectionRole(react::SelectionRole role) {
  switch (role) {
    case react::SelectionRole::None:
      return SelectionRole::None;
    case react::SelectionRole::Area:
      return SelectionRole::Area;
    case react::SelectionRole::List:
      return SelectionRole::List;
    case react::SelectionRole::Row:
      return SelectionRole::Row;
  }
}

bool canBePulled(const react::ShadowView& view) {
  if (view.componentHandle != react::AndroidSwipeRefreshLayoutShadowNode::Handle()) {
    return false;
  }
  const auto& props = static_cast<const react::AndroidSwipeRefreshLayoutProps&>(*view.props);
  return props.enabled && !props.refreshing;
}

} // namespace

Frame toFrame(const react::Rect& rect) {
  return {
      .x = rect.origin.x,
      .y = rect.origin.y,
      .width = rect.size.width,
      .height = rect.size.height,
  };
}

ViewData toViewData(const react::ShadowView& shadowView) {
  const auto& props = static_cast<const react::ViewProps&>(*shadowView.props);
  const auto& state = props.accessibilityState;
  const auto isInput = isTextInput(shadowView);
  const auto isReadOnly = isInput && !textInputProps(shadowView).editable;
  const auto borders = props.resolveBorderMetrics(shadowView.layoutMetrics);
  const auto& radii = borders.borderRadii;
  // Those above aren't mirrored along with their colors.
  const auto& widths = shadowView.layoutMetrics.borderWidth;
  auto toRadius = [](const react::CornerRadii& radius) {
    return CornerRadius{.horizontal = radius.horizontal, .vertical = radius.vertical};
  };
  // Whole pixels, so that lines are sharp, and never so thin that they vanish.
  auto toLineWidth = [scale = shadowView.layoutMetrics.pointScaleFactor](react::Float width) {
    return width > 0 ? std::max(std::round(width * scale), 1.0f) / scale : 0;
  };
  rust::Vec<BoxShadow> shadows;
  for (const auto& shadow : props.boxShadow) {
    shadows.push_back(BoxShadow{
        .x = shadow.offsetX,
        .y = shadow.offsetY,
        .blur = shadow.blurRadius,
        .spread = shadow.spreadDistance,
        .color = toDefaultBlack(shadow.color),
        .inset = shadow.inset,
    });
  }
  rust::Vec<Filter> filters;
  for (const auto& function : props.filter) {
    filters.push_back(toFilter(function));
  }
  addShadow(props, shadows, filters);
  rust::Vec<Filter> backdropFilters;
  for (const auto& function : props.backdropFilter) {
    backdropFilters.push_back(toFilter(function));
  }
  rust::Vec<SelectionRow> selectionRows;
  for (const auto& row : props.selectionRows) {
    selectionRows.push_back(
        SelectionRow{.id = rust::String::lossy(row.id), .index = row.index});
  }
  // Drawing is flat, so the parts of the matrix about depth aren't used.
  const auto transform = props.resolveTransform(shadowView.layoutMetrics);
  const auto& matrix = transform.matrix;
  auto frame = shadowView.layoutMetrics.frame;
  if (isModal(shadowView)) {
    // It covers the window, wherever it is in the tree.
    frame.origin = {};
  }
  return ViewData{
      .frame = toFrame(frame),
      .transform =
          Transform{
              .xx = matrix[0],
              .xy = matrix[1],
              .yx = matrix[4],
              .yy = matrix[5],
              .x0 = matrix[12],
              .y0 = matrix[13],
          },
      .hidden = shadowView.layoutMetrics.displayType == react::DisplayType::None ||
          (props.backfaceVisibility == react::BackfaceVisibility::Hidden && facesAway(transform)),
      .background_color = static_cast<uint32_t>(*props.backgroundColor),
      .backgrounds = toBackgrounds(props),
      .shadows = std::move(shadows),
      .filters = std::move(filters),
      .backdrop_filters = std::move(backdropFilters),
      // It does nothing in static views.
      .z_index = props.yogaStyle.positionType() == facebook::yoga::PositionType::Static
          ? 0
          : props.zIndex.value_or(0),
      .is_absolute =
          props.yogaStyle.positionType() == facebook::yoga::PositionType::Absolute,
      .opacity = props.opacity,
      .blend_mode = toBlendMode(props.mixBlendMode),
      .isolated = props.isolation == react::Isolation::Isolate,
      .corner_radii =
          CornerRadii{
              .top_left = toRadius(radii.topLeft),
              .top_right = toRadius(radii.topRight),
              .bottom_right = toRadius(radii.bottomRight),
              .bottom_left = toRadius(radii.bottomLeft),
          },
      .border_widths =
          Edges{
              .left = toLineWidth(widths.left),
              .top = toLineWidth(widths.top),
              .right = toLineWidth(widths.right),
              .bottom = toLineWidth(widths.bottom),
          },
      .border_colors =
          EdgeColors{
              .left = toDefaultBlack(borders.borderColors.left),
              .top = toDefaultBlack(borders.borderColors.top),
              .right = toDefaultBlack(borders.borderColors.right),
              .bottom = toDefaultBlack(borders.borderColors.bottom),
          },
      // React Native has one style for all sides.
      .border_style = toBorderStyle(borders.borderStyles.top),
      .outline =
          Outline{
              .width = toLineWidth(props.outlineWidth),
              .offset = props.outlineOffset,
              .color = toDefaultBlack(props.outlineColor),
              .style = toBorderStyle(props.outlineStyle),
          },
      .clips = props.getClipsContentToBounds(),
      .pointer_events = toPointerEvents(props.pointerEvents),
      .hit_slop =
          Edges{
              .left = props.hitSlop.left,
              .top = props.hitSlop.top,
              .right = props.hitSlop.right,
              .bottom = props.hitSlop.bottom,
          },
      .cursor = isInput && !isReadOnly && props.cursor == react::Cursor::Auto
          ? Cursor::Text
          : toCursor(props.cursor),
      // As on Android, disabled ones can't.
      .focusable = props.focusable && !isReadOnly && !(state && state->disabled),
      .selection_role = toSelectionRole(props.selectionRole),
      .selection_rows = std::move(selectionRows),
      .can_be_pulled = canBePulled(shadowView),
      .scrolling = toScrolling(shadowView),
      .snapping = toSnapping(shadowView),
  };
}

Image toImage(const react::ShadowView& view) {
  const auto& props = static_cast<const react::ImageProps&>(*view.props);
  // React Native picks the source that fits best, but sets its scale to the
  // screen's, and keeps the old headers when only those change.
  const auto picked = imageState(view).getImageSource();
  const auto original = std::find(props.sources.begin(), props.sources.end(), picked);
  const auto& source = original != props.sources.end() ? *original : picked;
  const auto toScale = [](react::Float scale) { return scale > 0 ? scale : 1; };
  return Image{
      .source = toImageSource(source),
      .scale = toScale(original != props.sources.end() ? original->scale : 0),
      .resize_mode = toResizeMode(props.resizeMode),
      .area = toFrame(view.layoutMetrics.getContentFrame()),
      .blur = props.blurRadius,
      .is_tinted = props.tintColor.has_value() && *props.tintColor,
      .tint = toDefaultBlack(props.tintColor.value_or(react::SharedColor{})),
      .default_source = toImageSource(props.defaultSource),
      .default_scale = toScale(props.defaultSource.scale),
  };
}

} // namespace host
