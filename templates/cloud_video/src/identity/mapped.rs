// SPDX-License-Identifier: GPL-3.0-or-later
//! Evidence for a title-dependent lookup after an approved mapping. Keep
//! both number spaces. Never derive a provider episode from a row position.
use super::{Episode, Kind, Namespace, Selection};
use omnira_source_sdk::capabilities::Failure;

#[derive(Debug)]
pub struct MappedRelease<'a> {
    pub native: Selection,
    pub provider: Selection,
    title: &'a str,
    year: u16,
    language: Option<&'a str>,
}

impl<'a> MappedRelease<'a> {
    /// The native work must already carry the publisher's IMDb alias.
    /// The caller supplies independently mapped provider coordinates.
    pub fn new(
        native: Selection,
        provider: Selection,
        title: &'a str,
        year: Option<u16>,
        language: Option<&'a str>,
    ) -> Result<Self, Failure> {
        native.validate()?;
        provider.validate()?;
        if native.kind != Kind::Anime
            || native.ids.get(Namespace::Kitsu).is_none()
            || provider.ids.get(Namespace::Imdb).is_none()
            || native.ids.get(Namespace::Imdb) != provider.ids.get(Namespace::Imdb)
            || !native.ids.agrees_with(&provider.ids)
            || native.edition != provider.edition
        {
            return Err(Failure::Stale);
        }
        match (native.episode, provider.kind, provider.episode) {
            (Episode::Movie, Kind::Movie, Episode::Movie)
            | (Episode::Absolute(_), Kind::Series, Episode::Season { .. })
            | (Episode::Season { .. }, Kind::Series, Episode::Season { .. }) => {}
            _ => return Err(Failure::Stale),
        }
        let year = year
            .filter(|n| (1888..=2199).contains(n))
            .ok_or(Failure::Unavailable)?;
        if title.trim() != title
            || title.len() > 256
            || !title.chars().any(char::is_alphanumeric)
            || title.contains(char::is_control)
            || title.contains(['/', '\\'])
            || language.is_some_and(|tag| {
                tag.len() > 32
                    || tag.split(['-', '_']).any(|part| {
                        part.is_empty()
                            || part.len() > 12
                            || !part.bytes().all(|c| c.is_ascii_alphanumeric())
                    })
            })
        {
            return Err(Failure::InvalidResponse);
        }
        Ok(Self {
            native,
            provider,
            title,
            year,
            language,
        })
    }

    /// Match only an exact reviewed target. No locale fallback, translated
    /// alias, nearest year, ranked season or absolute episode arithmetic.
    pub fn matches(
        &self,
        wanted: &Selection,
        title: &str,
        year: Option<u16>,
        language: Option<&str>,
    ) -> bool {
        wanted.ids.get(Namespace::Imdb) == self.provider.ids.get(Namespace::Imdb)
            && self.provider.matches(wanted)
            && self.title == title
            && year == Some(self.year)
            && language == self.language
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::Ids;

    fn source() -> Selection {
        let mut ids = Ids::one(Namespace::Kitsu, "17").unwrap();
        ids.insert(Namespace::Imdb, "tt420").unwrap();
        Selection::new(Kind::Anime, ids, Episode::Absolute(51), Some("dual")).unwrap()
    }

    fn provider(season: u32, episode: u32, cut: &str) -> Selection {
        Selection::new(
            Kind::Series,
            Ids::one(Namespace::Imdb, "tt420").unwrap(),
            Episode::Season { season, episode },
            Some(cut),
        )
        .unwrap()
    }

    #[test]
    fn exact_release_requires_both_sides_and_the_requested_voice() {
        let wanted = provider(4, 3, "dual");
        let release =
            MappedRelease::new(source(), wanted.clone(), "River", Some(2021), Some("ja")).unwrap();
        assert!(release.matches(&wanted, "River", Some(2021), Some("ja")));
        for wrong in [
            provider(1, 51, "dual"),
            provider(4, 4, "dual"),
            provider(4, 3, "dub"),
        ] {
            assert!(!release.matches(&wrong, "River", Some(2021), Some("ja")));
        }
        assert!(!release.matches(&wanted, "River II", Some(2021), Some("ja")));
        assert!(!release.matches(&wanted, "River", None, Some("ja")));
        assert!(!release.matches(&wanted, "River", Some(2021), Some("en")));
        assert!(MappedRelease::new(source(), wanted, "River", None, None).is_err());
    }

    #[test]
    fn explicitly_mapped_specials_never_turn_into_regular_episodes() {
        let special = provider(0, 2, "dual");
        let row = MappedRelease::new(source(), special.clone(), "River", Some(2021), None).unwrap();
        assert!(row.matches(&special, "River", Some(2021), None));
        assert!(!row.matches(&provider(1, 2, "dual"), "River", Some(2021), None));
        let mut foreign = special;
        foreign.ids = Ids::one(Namespace::Imdb, "tt421").unwrap();
        assert!(MappedRelease::new(source(), foreign, "River", Some(2021), None).is_err());
    }
}
