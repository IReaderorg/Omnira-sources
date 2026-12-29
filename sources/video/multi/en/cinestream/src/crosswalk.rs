// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1, CineStreamProvider.getExternalIds and
//! CineStreamExtractors.invokeAnimetoshoHttp. Only cross exact public IDs.
//! An anime ID alone never establishes a TV season or an episode ID.
use crate::catalog::{self, imdb_title as imdb_id};
use omnira_source_sdk::{
    host::{pagination, settings},
    preferences::Field,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const ORIGIN: &str = "https://arm.haglund.dev";
pub(crate) const EPISODES: &str = "https://api.ani.zip";
const OPTIONAL: &str = "catalog.anime_ids";
const ADD_EPISODES: &str = "catalog.anime_episodes";
const BLOCK: usize = 144;
const MAX: usize = 4096;

pub(crate) fn preference() -> Field {
    Field {
        key: OPTIONAL.into(),
        kind: "switch".into(),
        label: "Look up additional anime servers".into(),
        hint: Some("Share the Kitsu title ID with arm.haglund.dev when loading episodes.".into()),
        defaults: vec!["false".into()],
        ..Field::default()
    }
}

pub(crate) fn episode_preference() -> Field {
    Field {
        key: ADD_EPISODES.into(),
        kind: "switch".into(),
        label: "Look up exact anime episode IDs".into(),
        hint: Some("Share the Kitsu title ID with arm.haglund.dev and the matched MyAnimeList title ID with api.ani.zip.".into()),
        defaults: vec!["false".into()],
        ..Field::default()
    }
}

fn positive(id: &str) -> Option<u32> {
    let number = id.parse::<u32>().ok()?;
    (valid(number) && number.to_string() == id).then_some(number)
}

fn valid(id: u32) -> bool {
    id != 0 && id <= i32::MAX as u32
}

#[derive(Deserialize)]
struct ExternalIds {
    kitsu: u32,
    anilist: Option<u32>,
    myanimelist: Option<u32>,
    imdb: Option<String>,
}

fn selected(kitsu: u32, text: &str) -> Option<ExternalIds> {
    if text.len() > 8192 {
        return None;
    }
    let ids: ExternalIds = serde_json::from_str(text).ok()?;
    (ids.kitsu == kitsu).then_some(ids)
}

#[derive(Deserialize)]
struct Mappings {
    kitsu_id: u32,
    mal_id: u32,
    anilist_id: Option<u32>,
}

#[derive(Deserialize)]
struct Table {
    mappings: Mappings,
    #[serde(deserialize_with = "read_episodes")]
    episodes: Vec<u32>,
}

// Avoid materializing a catalog of synopses, translations and artwork for
// an ID lookup. The dictionary key is the provider's explicit episode number.
fn read_episodes<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Vec<u32>, D::Error> {
    use serde::de::{Error, MapAccess, Visitor};

    #[derive(Deserialize)]
    struct Row {
        #[serde(rename = "anidbEid")]
        eid: Option<u32>,
        #[serde(rename = "absoluteEpisodeNumber")]
        absolute: Option<u32>,
    }

    struct ByNumber;
    impl<'de> Visitor<'de> for ByNumber {
        type Value = Vec<u32>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("episode metadata keyed by explicit number")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut rows: M) -> Result<Vec<u32>, M::Error> {
            let mut numbers = BTreeSet::new();
            let mut ids = BTreeSet::new();
            let mut result = Vec::new();
            while let Some(key) = rows.next_key::<String>()? {
                let Some(n) = positive(&key).filter(|&v| v <= MAX as u32) else {
                    rows.next_value::<serde::de::IgnoredAny>()?;
                    continue;
                };
                if !numbers.insert(n) {
                    return Err(M::Error::custom("duplicate episode"));
                }
                let Some(row) = rows.next_value::<Option<Row>>()? else {
                    continue;
                };
                let Some(id) = row.eid.filter(|&v| valid(v)) else {
                    continue;
                };
                if row.absolute.is_some_and(|absolute| absolute != n) {
                    continue;
                }
                if !ids.insert(id) {
                    return Err(M::Error::custom("ambiguous episode"));
                }
                if result.len() < n as usize {
                    result.resize(n as usize, 0);
                }
                result[n as usize - 1] = id;
            }
            Ok(result)
        }
    }
    de.deserialize_map(ByNumber)
}

fn episodes(ids: &ExternalIds, text: &str) -> Option<Vec<u32>> {
    let rows: Table = serde_json::from_str(text).ok()?;
    let mapping = rows.mappings;
    if mapping.kitsu_id != ids.kitsu
        || Some(mapping.mal_id) != ids.myanimelist
        || mapping
            .anilist_id
            .zip(ids.anilist)
            .is_some_and(|(left, right)| left != right)
    {
        return None;
    }
    Some(rows.episodes)
}

fn request(url: &str) -> Option<String> {
    catalog::body(catalog::anonymous_get(url).ok()?).ok()
}

#[derive(Default)]
pub(crate) struct Mapping {
    pub(crate) anilist: Option<u32>,
    pub(crate) imdb: Option<String>,
    numbers: Vec<u32>,
}

// These records stay in the host's volatile continuation store for this
// one approved index. Neither signed URLs nor raw service replies are saved.
#[derive(Serialize, Deserialize)]
struct Header {
    kitsu: u32,
    anilist: Option<u32>,
    imdb: Option<String>,
    count: usize,
}

impl Mapping {
    pub(crate) fn episode(&self, n: u32) -> Option<u32> {
        self.numbers
            .get(n.checked_sub(1)? as usize)
            .copied()
            .filter(|&id| valid(id))
    }

    pub(crate) fn for_page(id: &str, next: bool, film: bool) -> Self {
        if !crate::SWITCHES.supported() || !crate::INDEX_CONTINUATIONS.supported() {
            return Self::default();
        }
        let use_series = settings::get(OPTIONAL).as_deref() == Some("true");
        let use_episodes = !film && settings::get(ADD_EPISODES).as_deref() == Some("true");
        let Some(kitsu) = positive(id).filter(|_| use_series || use_episodes) else {
            return Self::default();
        };
        if next {
            let mut resumed = Self::resume(kitsu).unwrap_or_default();
            if !use_series {
                resumed.anilist = None;
                resumed.imdb = None;
            }
            if !use_episodes {
                resumed.numbers.clear();
            }
            return resumed;
        }
        let url = format!("{ORIGIN}/api/v2/ids?source=kitsu&id={kitsu}");
        let Some(ids) = request(&url).and_then(|text| selected(kitsu, &text)) else {
            return Self::default();
        };
        let numbers = ids
            .myanimelist
            .filter(|&mal| use_episodes && valid(mal))
            .and_then(|mal| request(&format!("{EPISODES}/mappings?mal_id={mal}")))
            .and_then(|text| episodes(&ids, &text))
            .unwrap_or_default();
        Self {
            anilist: ids.anilist.filter(|&id| use_series && valid(id)),
            imdb: ids.imdb.filter(|id| use_series && imdb_id(id)),
            numbers,
        }
    }

    pub(crate) fn remember(&self, id: &str) -> Option<()> {
        if self.anilist.is_none() && self.imdb.is_none() && self.numbers.is_empty() {
            return None;
        }
        let kitsu = positive(id)?;
        let path = format!("cinestream/index/{kitsu}");
        let header = Header {
            kitsu,
            anilist: self.anilist,
            imdb: self.imdb.clone(),
            count: self.numbers.len(),
        };
        // At most 29 blocks of 144 integers and one header. This fits the
        // existing 32-entry budget even for an index of 4,096 episodes.
        let encoded = serde_json::to_string(&header).ok()?;
        pagination::remember(&path, 2, &encoded).ok()?;
        for (i, block) in self.numbers.chunks(BLOCK).enumerate() {
            let encoded = serde_json::to_string(&(i, block)).ok()?;
            pagination::remember(&path, 3 + i as u32, &encoded).ok()?;
        }
        Some(())
    }

    fn resume(kitsu: u32) -> Option<Self> {
        let path = format!("cinestream/index/{kitsu}");
        let fetch = |page| pagination::resume(&path, page).ok().flatten();
        let header: Header = serde_json::from_str(&fetch(2)?).ok()?;
        if header.kitsu != kitsu || header.count > MAX {
            return None;
        }
        let mut numbers = Vec::with_capacity(header.count);
        for i in 0..header.count.div_ceil(BLOCK) {
            let (index, block): (usize, Vec<u32>) =
                serde_json::from_str(&fetch(3 + i as u32)?).ok()?;
            if index != i || block.len() != BLOCK.min(header.count - numbers.len()) {
                return None;
            }
            numbers.extend(block);
        }
        Some(Self {
            anilist: header.anilist.filter(|&id| valid(id)),
            imdb: header.imdb.filter(|id| imdb_id(id)),
            numbers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_must_be_bound_to_the_exact_requested_title() {
        assert_eq!(
            selected(42, r#"{"kitsu":42,"anilist":7300}"#).and_then(|v| v.anilist),
            Some(7300)
        );
        for bad in [
            r#"{"kitsu":41,"anilist":7300}"#,
            r#"{"anilist":7300}"#,
            r#"{"kitsu":42,"anilist":7300,"anilist":7301}"#,
            r#"{"kitsu":42,"anilist":"7300"}"#,
        ] {
            assert!(selected(42, bad).is_none());
        }
    }

    #[test]
    fn exact_episode_ids_never_follow_row_order_or_conflicting_identifiers() {
        let ids = selected(42, r#"{"kitsu":42,"anilist":73,"myanimelist":55}"#).unwrap();
        let table = r#"{"mappings":{"mal_id":55,"kitsu_id":42,"anilist_id":73},"episodes":{"6":{"anidbEid":41},"S1":{"anidbEid":89},"2":{"anidbEid":32},"3":{"absoluteEpisodeNumber":5,"anidbEid":33}}}"#;
        let mapping = Mapping {
            numbers: episodes(&ids, table).unwrap(),
            ..Default::default()
        };
        assert_eq!(mapping.episode(2), Some(32));
        assert_eq!(mapping.episode(6), Some(41));
        assert_eq!(mapping.episode(3), None);
        assert_eq!(mapping.episode(0), None);
        for mismatch in [
            table.replace(":55", ":54"),
            table.replace(":42", ":43"),
            table.replace(":73", ":74"),
            table.replace(":41", ":32"),
            table.replace("\"6\"", "\"2\""),
        ] {
            assert!(episodes(&ids, &mismatch).is_none());
        }
    }
}
