use parley::{
    FontContext, FontFamilyName, GenericFamily,
    fontique::{FamilyId, QueryStatus},
};

#[derive(Default)]
pub struct Fonts {
    pub context: FontContext,
    with_color_emoji: Vec<GenericFamily>,
}

impl Fonts {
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
