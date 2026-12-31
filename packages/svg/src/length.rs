//! Lengths, which can be relative to the view box they're in.

use std::fmt;

use serde::{
    Deserialize, Deserializer,
    de::{Error, IgnoredAny, Visitor},
};
use thinpane_native::kurbo::Size;

use crate::font::DEFAULT_FONT_SIZE;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Absolute(f64),
    /// 1 is all of it.
    Relative(f64),
    /// 1 is the size of the font.
    Em(f64),
}

/// What 100% is.
#[derive(Debug, Clone, Copy)]
pub enum Reference {
    Width,
    Height,
    /// For those that aren't along an axis.
    Diagonal,
}

impl Default for Length {
    fn default() -> Self {
        Self::Absolute(0.0)
    }
}

impl Length {
    pub const FULL: Self = Self::Relative(1.0);

    pub fn resolve(self, viewport: Size, reference: Reference) -> f64 {
        match self {
            Self::Absolute(length) => length,
            // Only texts know which one they have.
            Self::Em(size) => size * DEFAULT_FONT_SIZE,
            Self::Relative(part) => {
                let whole = match reference {
                    Reference::Width => viewport.width,
                    Reference::Height => viewport.height,
                    Reference::Diagonal => {
                        viewport.width.hypot(viewport.height) / std::f64::consts::SQRT_2
                    }
                };
                part * whole
            }
        }
    }

    /// The same, given how large the font is.
    pub fn with_font(self, size: f64) -> Self {
        match self {
            Self::Em(part) => Self::Absolute(part * size),
            length => length,
        }
    }

    /// For those that are always relative to the font.
    pub fn of_font(self, size: f64) -> f64 {
        match self {
            Self::Absolute(length) => length,
            Self::Relative(part) | Self::Em(part) => part * size,
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let unit = text.trim_start_matches(|c: char| !c.is_ascii_alphabetic() && c != '%');
        // An exponent isn't a unit.
        let unit = match unit.strip_prefix(['e', 'E']) {
            Some(exponent) if !exponent.starts_with(['m', 'x']) => {
                exponent.trim_start_matches(|c: char| !c.is_ascii_alphabetic() && c != '%')
            }
            _ => unit,
        };
        let number: f64 = text.strip_suffix(unit)?.trim_end().parse().ok()?;
        let pixels = match unit {
            "%" => return Some(Self::Relative(number / 100.0)),
            "em" => return Some(Self::Em(number)),
            "ex" => return Some(Self::Em(number / 2.0)),
            "" | "px" => 1.0,
            "in" => 96.0,
            "cm" => 96.0 / 2.54,
            "mm" => 96.0 / 25.4,
            "pt" => 96.0 / 72.0,
            "pc" => 16.0,
            _ => return None,
        };
        Some(Self::Absolute(number * pixels))
    }
}

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct LengthVisitor;

        impl Visitor<'_> for LengthVisitor {
            type Value = Length;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a length")
            }

            fn visit_i64<E>(self, length: i64) -> Result<Length, E> {
                Ok(Length::Absolute(length as f64))
            }

            fn visit_f64<E>(self, length: f64) -> Result<Length, E> {
                Ok(Length::Absolute(length))
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Length, E> {
                Length::parse(text).ok_or_else(|| E::custom(format!("{text:?} isn't a length")))
            }
        }

        deserializer.deserialize_any(LengthVisitor)
    }
}

/// Reads one that can also be a word, which is as if it wasn't there.
pub fn read_if_known<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Length>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Any {
        Length(Length),
        Other(IgnoredAny),
    }

    Ok(match Any::deserialize(deserializer)? {
        Any::Length(length) => Some(length),
        Any::Other(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_units() {
        for (text, length) in [
            ("10", Length::Absolute(10.0)),
            (" -.5px ", Length::Absolute(-0.5)),
            ("1e2", Length::Absolute(100.0)),
            ("1e-1pc", Length::Absolute(1.6)),
            ("3pt", Length::Absolute(4.0)),
            ("25%", Length::Relative(0.25)),
            ("-.35em", Length::Em(-0.35)),
            ("2e1em", Length::Em(20.0)),
            ("3ex", Length::Em(1.5)),
        ] {
            assert_eq!(Length::parse(text), Some(length), "{text}");
        }
        for text in ["", "px", "auto", "1 2", "3 apples"] {
            assert_eq!(Length::parse(text), None, "{text}");
        }
    }

    #[test]
    fn is_relative_to_the_viewport() {
        let half = |reference| Length::Relative(0.5).resolve(Size::new(30.0, 40.0), reference);
        assert_eq!(half(Reference::Width), 15.0);
        assert_eq!(half(Reference::Height), 20.0);
        assert!((half(Reference::Diagonal) - 17.677_67).abs() < 1e-4);
    }
}
