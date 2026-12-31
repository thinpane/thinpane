//! Whether an app is laid out from right to left, as for Arabic or Hebrew.

use std::{
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use icu_locale::{LanguageIdentifier, LocaleDirectionality};
use serde::{Deserialize, Serialize};
use thinpane_native::Module;
use thinpane_runtime::LayoutDirection;

/// What the app chose with `I18nManager`. It counts from the next time that it starts,
/// like on phones, because JavaScript reads the direction only once.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Choices {
    /// Whether it follows the user's language.
    allows_right_to_left: bool,
    /// Whatever the language.
    forces_right_to_left: bool,
    swaps_left_and_right: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            allows_right_to_left: true,
            forces_right_to_left: false,
            swaps_left_and_right: true,
        }
    }
}

impl Choices {
    fn direction(self, language: Option<&str>) -> LayoutDirection {
        let follows = || self.allows_right_to_left && language.is_some_and(is_right_to_left);
        if !self.forces_right_to_left && !follows() {
            LayoutDirection::LeftToRight
        } else if self.swaps_left_and_right {
            LayoutDirection::Mirrored
        } else {
            LayoutDirection::RightToLeft
        }
    }
}

fn is_right_to_left(language: &str) -> bool {
    LanguageIdentifier::try_from_str(language)
        .is_ok_and(|language| LocaleDirectionality::new_common().is_right_to_left(&language))
}

/// What JavaScript learns from the module.
#[derive(Clone, Copy, Serialize)]
struct Constants {
    #[serde(rename = "isRTL")]
    is_right_to_left: bool,
    #[serde(rename = "doLeftAndRightSwapInRTL")]
    swaps_left_and_right: bool,
}

/// Where the choices of an app are kept.
struct Store {
    /// None if the user has no folder for settings.
    file: Option<PathBuf>,
    choices: Mutex<Choices>,
}

impl Store {
    fn open(app: &str) -> Self {
        let file = dirs::config_dir().map(|folder| folder.join(app).join("thinpane.json"));
        // There's none until the app chooses something.
        let text = file.as_ref().and_then(|file| fs::read(file).ok());
        let choices = text.and_then(|text| serde_json::from_slice(&text).ok());
        Self {
            file,
            choices: Mutex::new(choices.unwrap_or_default()),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Choices)) {
        let mut choices = self.choices.lock().unwrap();
        let old = *choices;
        change(&mut choices);
        // Many apps choose the same each time they start.
        if *choices != old
            && let Err(error) = self.save(*choices)
        {
            eprintln!("warning: failed to save what the app chose with I18nManager: {error}");
        }
    }

    fn save(&self, choices: Choices) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Err(io::Error::other("there's no folder for settings"));
        };
        fs::create_dir_all(file.parent().expect("it's in a folder"))?;
        fs::write(file, serde_json::to_vec(&choices)?)
    }
}

/// The direction for an app that starts now, and React Native's module to change it.
pub fn start(app: &str) -> (LayoutDirection, Module) {
    let store = Store::open(app);
    let choices = *store.choices.lock().unwrap();
    let direction = choices.direction(sys_locale::get_locale().as_deref());
    let constants = Constants {
        is_right_to_left: direction != LayoutDirection::LeftToRight,
        swaps_left_and_right: choices.swaps_left_and_right,
    };
    (direction, module(store, constants))
}

fn module(store: Store, constants: Constants) -> Module {
    let store = Arc::new(store);
    let setter = |set: fn(&mut Choices, bool)| {
        let store = Arc::clone(&store);
        move |value| {
            store.change(|choices| set(choices, value));
            Ok(())
        }
    };
    Module::new("I18nManager")
        .function("getConstants", move || Ok(constants))
        .function(
            "allowRTL",
            setter(|choices, value| choices.allows_right_to_left = value),
        )
        .function(
            "forceRTL",
            setter(|choices, value| choices.forces_right_to_left = value),
        )
        .function(
            "swapLeftAndRightInRTL",
            setter(|choices, value| choices.swaps_left_and_right = value),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_language() {
        let direction = |language| Choices::default().direction(language);
        for language in [
            "ar",
            "ar-EG",
            "he-IL",
            "fa-IR",
            "ur-PK",
            "ckb-IQ",
            "pa-Arab-PK",
        ] {
            assert_eq!(direction(Some(language)), LayoutDirection::Mirrored);
        }
        for language in ["en-US", "it", "ja-JP", "pa-IN", "C", "POSIX", ""] {
            assert_eq!(direction(Some(language)), LayoutDirection::LeftToRight);
        }
        assert_eq!(direction(None), LayoutDirection::LeftToRight);
    }

    #[test]
    fn follows_the_app() {
        let refuses = Choices {
            allows_right_to_left: false,
            ..Choices::default()
        };
        assert_eq!(refuses.direction(Some("ar")), LayoutDirection::LeftToRight);
        let forces = Choices {
            forces_right_to_left: true,
            ..refuses
        };
        assert_eq!(forces.direction(Some("en")), LayoutDirection::Mirrored);
        let keeps_sides = Choices {
            swaps_left_and_right: false,
            ..forces
        };
        assert_eq!(keeps_sides.direction(None), LayoutDirection::RightToLeft);
    }
}
