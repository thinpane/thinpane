use std::{fs, io, path::Path, sync::Arc};

use parley::{
    FontContext, FontFamilyName, GenericFamily,
    fontique::{Collection, CollectionOptions, FamilyId, FontInfoOverride, QueryStatus},
};
use peniko::Blob;

/// For text that doesn't choose a font. On Windows, `sans-serif` is Arial instead of the
/// system's own font.
pub const DEFAULT: GenericFamily = if cfg!(windows) {
    GenericFamily::SystemUi
} else {
    GenericFamily::SansSerif
};

/// A font that comes with an app.
#[derive(Debug, Clone)]
pub struct FontFile {
    /// The file's, without its extension.
    name: String,
    data: Blob<u8>,
}

impl FontFile {
    pub fn load(path: &Path) -> io::Result<Self> {
        let font = Self {
            name: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            data: Blob::new(Arc::new(fs::read(path)?)),
        };
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        if collection
            .register_fonts(font.data.clone(), None)
            .is_empty()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "it isn't a TrueType or OpenType font",
            ));
        }
        Ok(font)
    }
}

#[derive(Default)]
pub struct Fonts {
    pub context: FontContext,
    with_color_emoji: Vec<GenericFamily>,
}

impl Fonts {
    /// Fonts have two names: their family's, and their file's. On phones, apps
    /// use the second to pick one font of a family, like `Inter-Bold`. A family
    /// takes the place of the system's with the same name.
    pub fn add(&mut self, font: &FontFile) {
        let collection = &mut self.context.collection;
        collection.register_fonts(font.data.clone(), None);
        let by_file = FontInfoOverride {
            family_name: Some(&font.name),
            ..FontInfoOverride::default()
        };
        collection.register_fonts(font.data.clone(), Some(by_file));
    }

    /// Puts the emoji font before the first other font in the family with emoji.
    ///
    /// Parley looks for emoji in a style's own fonts first. On Linux, the system
    /// lists fonts for every character under each generic family, and those
    /// include black-and-white emoji. Looking through them takes a while, so
    /// call this only when there are emoji to show.
    pub fn prefer_color_emoji(&mut self, generic: GenericFamily) {
        if self.with_color_emoji.contains(&generic) {
            return;
        }
        self.with_color_emoji.push(generic);

        let collection = &mut self.context.collection;
        let emoji = collection.generic_families(GenericFamily::Emoji).next();
        let mut families: Vec<_> = collection.generic_families(generic).collect();
        let Some(emoji) = emoji.filter(|emoji| self.has_emoji(*emoji)) else {
            return;
        };
        if let Some(index) = families.iter().position(|family| self.has_emoji(*family)) {
            families.insert(index, emoji);
            self.context
                .collection
                .set_generic_families(generic, families.into_iter());
        }
    }

    fn has_emoji(&mut self, family: FamilyId) -> bool {
        let mut found = false;
        let fonts = &mut self.context;
        let mut query = fonts.collection.query(&mut fonts.source_cache);
        query.set_families([family]);
        query.matches_with(|font| {
            let glyph = font.charmap().and_then(|charmap| charmap.map('👋'));
            found = glyph.is_some_and(|glyph| glyph != 0);
            QueryStatus::Stop
        });
        found
    }
}

/// Whether the text has characters from the blocks that contain emoji.
pub fn may_have_emoji(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{231a}'..='\u{2b55}' | '\u{1f000}'..='\u{1faff}'))
}

pub fn parse_family(name: &str) -> FontFamilyName<'_> {
    match GenericFamily::parse(name) {
        Some(generic) => FontFamilyName::Generic(generic),
        None => FontFamilyName::named(name),
    }
}
