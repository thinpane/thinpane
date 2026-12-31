//! What letters look like.

use serde::{Deserialize, Deserializer, de::IgnoredAny};
use thinpane_native::text;

use crate::length::{Length, read_if_known};

/// Those that an element sets itself.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FontAttributes {
    font_family: Option<Box<str>>,
    #[serde(deserialize_with = "read_if_known")]
    font_size: Option<Length>,
    font_weight: Option<Weight>,
    font_style: Option<String>,
    font_feature_settings: Option<Box<str>>,
    font_variation_settings: Option<Box<str>>,
    font_variant_ligatures: Option<String>,
    #[serde(deserialize_with = "read_if_known")]
    letter_spacing: Option<Length>,
    #[serde(deserialize_with = "read_if_known")]
    word_spacing: Option<Length>,
    #[serde(deserialize_with = "read_if_known")]
    kerning: Option<Length>,
    text_anchor: Option<Anchor>,
    text_decoration: Option<Decoration>,
}

/// Reads those of an element, which often are none.
pub fn read_font<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Box<FontAttributes>>, D::Error> {
    let font = FontAttributes::deserialize(deserializer)?;
    Ok((!font.is_empty()).then(|| Box::new(font)))
}

impl FontAttributes {
    fn is_empty(&self) -> bool {
        self.font_family.is_none()
            && self.font_size.is_none()
            && self.font_weight.is_none()
            && self.font_style.is_none()
            && self.font_feature_settings.is_none()
            && self.font_variation_settings.is_none()
            && self.font_variant_ligatures.is_none()
            && self.letter_spacing.is_none()
            && self.word_spacing.is_none()
            && self.kerning.is_none()
            && self.text_anchor.is_none()
            && self.text_decoration.is_none()
    }
}

#[derive(Clone, Copy)]
enum Weight {
    Absolute(f32),
    Bolder,
    Lighter,
    /// The same as around it.
    Unknown,
}

impl<'de> Deserialize<'de> for Weight {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Number(f32),
            Text(String),
            Other(IgnoredAny),
        }

        Ok(match Raw::deserialize(deserializer)? {
            Raw::Number(weight) => Self::Absolute(weight),
            Raw::Text(text) => match text.trim() {
                "normal" => Self::Absolute(400.0),
                "bold" => Self::Absolute(700.0),
                "bolder" => Self::Bolder,
                "lighter" => Self::Lighter,
                number => number.parse().map_or(Self::Unknown, Self::Absolute),
            },
            Raw::Other(_) => Self::Unknown,
        })
    }
}

impl Weight {
    /// As CSS says.
    fn inside(self, around: f32) -> f32 {
        match self {
            Self::Absolute(weight) => weight.clamp(1.0, 1000.0),
            Self::Bolder => match around {
                ..350.0 => 400.0,
                350.0..550.0 => 700.0,
                _ => around.max(900.0),
            },
            Self::Lighter => match around {
                ..550.0 => around.min(100.0),
                550.0..750.0 => 400.0,
                _ => 700.0,
            },
            Self::Unknown => around,
        }
    }
}

/// Which part of a text is where it's placed.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(from = "String")]
pub enum Anchor {
    Start,
    Middle,
    End,
}

impl From<String> for Anchor {
    fn from(anchor: String) -> Self {
        match anchor.as_str() {
            "middle" => Self::Middle,
            "end" => Self::End,
            _ => Self::Start,
        }
    }
}

/// The lines that text has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(from = "String")]
pub struct Decoration {
    pub is_under: bool,
    pub is_over: bool,
    pub is_through: bool,
}

impl From<String> for Decoration {
    fn from(decoration: String) -> Self {
        Self {
            is_under: decoration.contains("underline"),
            is_over: decoration.contains("overline"),
            is_through: decoration.contains("line-through"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Font<'a> {
    family: Option<&'a str>,
    pub size: f64,
    weight: f32,
    is_italic: bool,
    features: &'a str,
    variations: &'a str,
    has_ligatures: bool,
    letter_spacing: f64,
    word_spacing: f64,
    /// Takes the place of what the font says about letters that fit well together.
    kerning: Option<f64>,
    pub anchor: Anchor,
    pub decoration: Decoration,
}

/// That of `react-native-svg`.
pub const DEFAULT_FONT_SIZE: f64 = 12.0;

impl Default for Font<'_> {
    fn default() -> Self {
        Self {
            family: None,
            size: DEFAULT_FONT_SIZE,
            weight: 400.0,
            is_italic: false,
            features: "",
            variations: "",
            has_ligatures: true,
            letter_spacing: 0.0,
            word_spacing: 0.0,
            kerning: None,
            anchor: Anchor::Start,
            decoration: Decoration::default(),
        }
    }
}

impl<'a> Font<'a> {
    /// That of an element inside of one with this.
    pub fn inside(&self, own: &'a FontAttributes) -> Self {
        let size = own
            .font_size
            .map_or(self.size, |size| size.of_font(self.size));
        let length = |length: Option<Length>| length.map(|length| length.of_font(size));
        Self {
            family: own.font_family.as_deref().or(self.family),
            size,
            weight: own
                .font_weight
                .map_or(self.weight, |weight| weight.inside(self.weight)),
            is_italic: own
                .font_style
                .as_ref()
                .map_or(self.is_italic, |style| style != "normal"),
            features: own
                .font_feature_settings
                .as_deref()
                .unwrap_or(self.features),
            variations: own
                .font_variation_settings
                .as_deref()
                .unwrap_or(self.variations),
            has_ligatures: own
                .font_variant_ligatures
                .as_ref()
                .map_or(self.has_ligatures, |ligatures| ligatures != "none"),
            letter_spacing: length(own.letter_spacing).unwrap_or(self.letter_spacing),
            word_spacing: length(own.word_spacing).unwrap_or(self.word_spacing),
            kerning: length(own.kerning).or(self.kerning),
            anchor: own.text_anchor.unwrap_or(self.anchor),
            decoration: own.text_decoration.unwrap_or(self.decoration),
        }
    }

    /// How much space there is after a letter, besides its own.
    pub fn spacing(&self, is_space: bool) -> f64 {
        let word = if is_space { self.word_spacing } else { 0.0 };
        self.letter_spacing + self.kerning.unwrap_or(0.0) + word
    }

    /// Lays out text with it. `features` is what's left of a call before.
    pub fn style<'b>(&'b self, features: &'b mut String) -> text::Style<'b> {
        features.clear();
        // Letters with space between them can't be joined, unless their script needs that.
        if !self.has_ligatures || self.letter_spacing != 0.0 {
            features.push_str(r#""liga" 0, "clig" 0"#);
        }
        for more in [
            self.kerning.map_or("", |_| r#""kern" 0"#),
            match self.features {
                "normal" => "",
                features => features,
            },
        ] {
            if !more.is_empty() && !features.is_empty() {
                features.push_str(", ");
            }
            features.push_str(more);
        }
        text::Style {
            font_family: self.family,
            font_size: self.size as f32,
            font_weight: self.weight,
            italic: self.is_italic,
            font_features: features,
            font_variations: match self.variations {
                "normal" => "",
                variations => variations,
            },
            ..text::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherits() {
        let outer = FontAttributes {
            font_family: Some("Some".into()),
            font_size: Some(Length::Absolute(20.0)),
            font_weight: Some(Weight::Bolder),
            letter_spacing: Some(Length::Em(0.1)),
            ..FontAttributes::default()
        };
        let inner = FontAttributes {
            font_size: Some(Length::Relative(0.5)),
            font_weight: Some(Weight::Lighter),
            word_spacing: Some(Length::Em(1.0)),
            ..FontAttributes::default()
        };
        let outer = Font::default().inside(&outer);
        assert_eq!((outer.size, outer.weight), (20.0, 700.0));
        let inner = outer.inside(&inner);
        assert_eq!((inner.size, inner.weight), (10.0, 400.0));
        assert_eq!(inner.family, Some("Some"));
        // Lengths are those of the element that sets them.
        assert_eq!((inner.spacing(false), inner.spacing(true)), (2.0, 12.0));
    }

    #[test]
    fn turns_features_off() {
        let mut features = String::new();
        let font = Font::default();
        assert_eq!(font.style(&mut features).font_features, "");
        let font = Font {
            kerning: Some(0.0),
            features: r#""tnum""#,
            has_ligatures: false,
            ..font
        };
        assert_eq!(
            font.style(&mut features).font_features,
            r#""liga" 0, "clig" 0, "kern" 0, "tnum""#
        );
    }
}
