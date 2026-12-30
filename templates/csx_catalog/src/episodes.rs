// SPDX-License-Identifier: GPL-3.0-or-later
use super::clean;
use europe_video::{Fail, Result};
use std::collections::{BTreeMap, BTreeSet};
use video_listings::{Episode, MAX_EPISODES};

#[derive(Default)]
pub(super) struct Numbers {
    serial: bool,
    pub seasons: BTreeSet<u32>,
    episodes: BTreeSet<(Option<u32>, u32)>,
}

// An article can repeat a heading for different resolutions, contain a ZIP
// or give only a season. Never turn a row index or a quality into an episode.
fn coordinate<'a>(word: &'a str, prefixes: &[&str]) -> Option<(u32, &'a str)> {
    let rest = prefixes
        .iter()
        .find_map(|s| word.strip_prefix(s))?
        .trim_start_matches([' ', '.', '-', ':', '_', '#']);
    let n = rest.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&n) {
        return None;
    }
    Some((rest[..n].parse().ok()?, &rest[n..]))
}

// An episode range is not a single media file. A resolution or size after
// a separator is descriptive metadata, not an additional episode number.
fn range_tail(rest: &str) -> bool {
    let tail = rest.trim_start();
    let Some(value) = [
        "-", "–", "—", "to ", "through ", "&", ",", "/", "+", ".", "and ",
    ]
    .iter()
    .find_map(|prefix| tail.strip_prefix(prefix))
    .map(str::trim_start) else {
        return false;
    };
    let digits = value.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return false;
    }
    let suffix = &value[digits..];
    !["p", "k", "mb", "gb", "bit", "fps", "hz", "ch"]
        .iter()
        .any(|unit| {
            suffix
                .trim_start()
                .strip_prefix(unit)
                .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphanumeric()))
        })
}

#[derive(Clone, Copy, Default)]
pub(super) struct Marker {
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub ambiguous: bool,
    pub serial: bool,
}

impl Marker {
    fn record(&mut self, season: bool, number: u32, rest: &str) {
        self.serial = true;
        let slot = if season {
            &mut self.season
        } else {
            &mut self.episode
        };
        if (!season && number == 0)
            || slot.replace(number).is_some_and(|prior| prior != number)
            || range_tail(rest)
        {
            self.ambiguous = true;
        }
    }

    pub fn parse(heading: &str) -> Self {
        let mut result = Self::default();
        if heading.len() > 1024 {
            result.ambiguous = true;
            return result;
        }
        let text = heading.to_ascii_lowercase();
        let bytes = text.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if !b.is_ascii_alphanumeric() || (i > 0 && bytes[i - 1].is_ascii_alphanumeric()) {
                continue;
            }
            let mut word = &text[i..];
            if b.is_ascii_digit() {
                // Explicit season x episode form, never image dimensions.
                let width = word.bytes().take_while(u8::is_ascii_digit).count();
                if width <= 2
                    && word[width..].starts_with('x')
                    && let Some((episode, tail)) = coordinate(&word[width..], &["x"])
                    && !tail.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && let Ok(season) = word[..width].parse()
                {
                    result.record(true, season, "");
                    result.record(false, episode, tail);
                }
                continue;
            }
            if let Some((number, tail)) = coordinate(word, &["specials", "special", "ova", "sp"]) {
                if !tail.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                    result.record(true, 0, "");
                    result.record(false, number, tail);
                } else {
                    result.serial = true;
                    result.ambiguous = true;
                }
                continue;
            }
            if ["specials", "special", "ova"].iter().any(|prefix| {
                word.strip_prefix(prefix).is_some_and(|s| {
                    let after = s.trim_start_matches([' ', '.', '-', ':', '_', '#']);
                    after.is_empty() || coordinate(after, &["episode", "ep", "e"]).is_some()
                })
            }) {
                result.record(true, 0, "");
            }
            if let Some((number, rest)) = coordinate(word, &["seasons", "season", "s"]) {
                if rest.starts_with(|c: char| c.is_ascii_alphabetic())
                    && coordinate(rest, &["episode", "ep", "e"]).is_none()
                {
                    continue;
                }
                result.record(true, number, rest);
                word = rest;
            }
            if let Some((number, rest)) =
                coordinate(word, &["episodes", "episode", "eps", "ep", "e"])
            {
                if rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                    if coordinate(rest, &["episode", "ep", "e"]).is_some() {
                        result.serial = true;
                        result.ambiguous = true;
                    }
                    continue;
                }
                result.record(false, number, rest);
            }
        }
        result
    }
}

impl Numbers {
    pub fn observe(&mut self, heading: &str) -> Result<()> {
        if heading.len() > 1024 || heading.to_ascii_lowercase().contains("zip") {
            return Ok(());
        }
        let row = Marker::parse(heading);
        self.serial |= row.serial;
        if !row.ambiguous {
            if let Some(season) = row.season {
                self.seasons.insert(season);
            }
            if let Some(number) = row.episode {
                self.episodes.insert((row.season, number));
            }
        }
        if self.seasons.len() > 128 || self.episodes.len() > MAX_EPISODES {
            return Err(Fail::InvalidResponse);
        }
        Ok(())
    }

    pub fn include(&mut self, rows: &[Episode]) -> Result<()> {
        for row in rows {
            if let Some(season) = row.season {
                self.seasons.insert(season);
            }
            if let Some(number) = row.number {
                self.episodes.insert((row.season, number));
            }
        }
        if self.seasons.len() > 128 || self.episodes.len() > MAX_EPISODES {
            return Err(Fail::InvalidResponse);
        }
        Ok(())
    }

    pub fn is_serial(&self) -> bool {
        self.serial
    }

    pub fn entries(&self, meta: Option<&[Video]>) -> Result<Vec<Episode>> {
        let mut rows = BTreeMap::new();
        for (season, number) in &self.episodes {
            let season = match (season, self.seasons.len()) {
                (None, 1) if self.seasons.contains(&0) => continue,
                (None, 1) => self.seasons.first().copied(),
                (None, 2..) => continue,
                (&season, _) => season,
            };
            rows.insert((season, *number), None);
        }
        // Cinemeta can name a published coordinate or enumerate a season
        // actually listed on the article. Never attach another season.
        if let Some(videos) = meta {
            if videos.len() > 2048 {
                return Err(Fail::InvalidResponse);
            }
            let specified: BTreeSet<_> = self.episodes.iter().map(|(s, _)| *s).collect();
            for video in videos {
                let key = (Some(video.season), video.episode);
                if video.episode == 0 || video.season == 0 && !rows.contains_key(&key) {
                    continue;
                }
                if !rows.contains_key(&key)
                    && (!self.seasons.contains(&video.season)
                        || specified.contains(&key.0)
                        || specified.contains(&None))
                {
                    continue;
                }
                let name = video
                    .name
                    .as_deref()
                    .or(video.title.as_deref())
                    .and_then(|s| clean(s, 512));
                if let Some(existing) = rows.get(&key).and_then(Option::as_ref)
                    && name.as_ref().is_some_and(|s| s != existing)
                {
                    return Err(Fail::InvalidResponse);
                }
                if name.is_some() || !rows.contains_key(&key) {
                    rows.insert(key, name);
                }
                if rows.len() > MAX_EPISODES {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
        Ok(rows
            .into_iter()
            .map(|((season, number), name)| {
                let id = match season {
                    Some(s) => episode_key(s, number),
                    None => format!("E{number:02}"),
                };
                Episode {
                    name: name.unwrap_or_else(|| id.clone()),
                    id,
                    season,
                    number: Some(number),
                }
            })
            .collect())
    }
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
pub(super) enum CaptionField<T> {
    Valid(T),
    // This optional field never invalidates an otherwise readable listing.
    Other(serde::de::IgnoredAny),
}

impl<T: PartialEq> CaptionField<T> {
    pub(super) fn matches(&self, expected: &T) -> bool {
        matches!(self, Self::Valid(actual) if actual == expected)
    }
}

#[derive(serde::Deserialize)]
pub(super) struct Video {
    id: Option<CaptionField<String>>,
    #[serde(rename = "imdbSeason")]
    imdb_season: Option<CaptionField<u32>>,
    #[serde(rename = "imdbEpisode")]
    imdb_episode: Option<CaptionField<u32>>,
    season: u32,
    episode: u32,
    name: Option<String>,
    title: Option<String>,
}

fn episode_key(season: u32, number: u32) -> String {
    format!("S{season:02}E{number:02}")
}

impl Numbers {
    // Use coordinates observed together before entries() fills in an implied
    // season or the playback scan discovers additional links.
    pub(super) fn explicit_caption_parts(&self) -> BTreeSet<String> {
        self.episodes
            .iter()
            .filter_map(|&(season, number)| {
                let season = season?;
                (season > 0 && number > 0).then(|| episode_key(season, number))
            })
            .collect()
    }

    pub(super) fn caption_key(&self, video: &Video, imdb: &str) -> Option<(String, bool)> {
        let (season, number) = (video.season, video.episode);
        // Metadata can fill in the catalog, but never supply a missing
        // article coordinate for a request to a separate service.
        if season == 0 || number == 0 || !self.episodes.contains(&(Some(season), number)) {
            return None;
        }
        let exact = video
            .id
            .as_ref()
            .is_some_and(|id| id.matches(&format!("{imdb}:{season}:{number}")))
            && video
                .imdb_season
                .as_ref()
                .is_none_or(|s| s.matches(&season))
            && video
                .imdb_episode
                .as_ref()
                .is_none_or(|n| n.matches(&number));
        Some((episode_key(season, number), exact))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_subtitle_lookups_require_both_numbers_on_the_same_row() {
        let mut article = Numbers::default();
        for label in [
            "S01E02 720p",
            "S01E02 1080p",
            "Episode 3",
            "S01E04-E05",
            "Special 6",
            "S01E07 ZIP",
            "S01E00",
            "Season 2 Episode 8",
        ] {
            article.observe(label).unwrap();
        }
        assert_eq!(
            article.explicit_caption_parts(),
            BTreeSet::from(["S01E02".into(), "S02E08".into()])
        );
    }

    #[test]
    fn distinct_seasons_keep_their_numbers_and_qualities_do_not_create_rows() {
        let mut index = Numbers::default();
        for row in [
            "1920p",
            "S02E01",
            "Season 01 Episode 03",
            "S01E03 1080p",
            "Season 1 Ep.02",
            "Episode 7 (Zip)",
            "Ep 5-7",
            "EP 8",
            "Series 2025",
        ] {
            index.observe(row).unwrap();
        }
        let rows = index.entries(None).unwrap();
        assert_eq!(
            rows.iter().map(|e| &*e.id).collect::<Vec<_>>(),
            ["S01E02", "S01E03", "S02E01"]
        );
    }

    #[test]
    fn exact_article_coordinate_or_a_named_season_is_required_for_metadata() {
        let mut index = Numbers::default();
        index.observe("Season 2 1080p").unwrap();
        index.observe("S01E03").unwrap();
        let meta = [(2, 1), (1, 3), (1, 4), (3, 8)].map(|(season, episode)| Video {
            id: None,
            imdb_season: None,
            imdb_episode: None,
            season,
            episode,
            name: Some(format!("Item {episode}")),
            title: None,
        });
        let rows = index.entries(Some(&meta)).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "Item 3");
        assert_eq!(rows[1].id, "S02E01");
    }

    #[test]
    fn season_alone_is_not_an_episode() {
        let mut index = Numbers::default();
        index.observe("Season 10 720p").unwrap();
        assert!(index.is_serial());
        assert!(index.entries(None).unwrap().is_empty());
    }
}

#[cfg(test)]
mod marker_cases {
    use super::*;

    #[test]
    fn bundles_and_fractional_numbers_never_resolve_as_a_single_episode_or_movie() {
        for label in [
            "Episodes 1-3",
            "S01E02–E03",
            "Season 1 to 2 Episode 3",
            "Ep 2.5",
            "E01 & 02",
            "S02E03E04",
            "Episode 2 through 5",
            "2x03 + 4",
            "S01 Special 2",
        ] {
            let mut numbers = Numbers::default();
            numbers.observe(label).unwrap();
            assert!(numbers.is_serial(), "{label}");
            assert!(numbers.entries(None).unwrap().is_empty(), "{label}");
        }
    }

    #[test]
    fn a_specials_heading_does_not_reassign_unscoped_episodes() {
        let mut index = Numbers::default();
        for label in ["Specials", "Episode 2", "S00E00", "Special 4", "OVA 0"] {
            index.observe(label).unwrap();
        }
        let meta = [Video {
            id: None,
            imdb_season: None,
            imdb_episode: None,
            season: 0,
            episode: 3,
            title: None,
            name: None,
        }];
        let rows = index.entries(Some(&meta)).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "S00E04");
        assert!(Marker::parse("Special E2 S01E02").ambiguous);
    }

    #[test]
    fn explicit_specials_and_quality_suffixes_preserve_coordinates() {
        let mut numbers = Numbers::default();
        for label in [
            "S00E01",
            "Special 2",
            "OVA 3",
            "02x10",
            "Season 2 Episode 11 - 720p",
        ] {
            numbers.observe(label).unwrap();
        }
        let episodes = numbers.entries(None).unwrap();
        assert_eq!(
            episodes
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["S00E01", "S00E02", "S00E03", "S02E10", "S02E11"]
        );
        assert!(!Marker::parse("Special Edition 1920x1080").serial);
    }
}
